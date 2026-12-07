import Gio from 'gi://Gio';
import GLib from 'gi://GLib';
import Shell from 'gi://Shell';
import St from 'gi://St';
import { Extension } from 'resource:///org/gnome/shell/extensions/extension.js';

const DBUS_IFACE_XML = `
<node>
  <interface name="io.github.jovijovi.Frosted.GnomeBlur">
    <method name="SetBlur">
      <arg type="u" direction="in" name="radius"/>
      <arg type="u" direction="in" name="corner_radius"/>
      <arg type="b" direction="in" name="enabled"/>
    </method>
    <method name="GetStatus">
      <arg type="b" direction="out" name="active"/>
      <arg type="u" direction="out" name="radius"/>
    </method>
  </interface>
</node>
`;

const DBUS_NAME = 'io.github.jovijovi.Frosted.GnomeBlur';
const DBUS_PATH = '/io/github/jovijovi/Frosted/GnomeBlur';

function isFrostedAppWindow(metaWindow) {
    if (!metaWindow)
        return false;
    const wmClass = (metaWindow.get_wm_class?.() ?? '').toLowerCase();
    const wmInstance = (metaWindow.get_wm_class_instance?.() ?? '').toLowerCase();
    return wmClass.includes('frosted') || wmInstance.includes('frosted');
}

function isFrostedMainWindow(metaWindow) {
    if (!isFrostedAppWindow(metaWindow))
        return false;
    return (metaWindow.get_title?.() ?? '') === 'Frosted';
}

function setBlurEffectStrength(effect, radius) {
    // GNOME 46+ exposes `radius`; GNOME 45 exposes `sigma`.
    if ('radius' in effect)
        effect.radius = radius;
    else if ('sigma' in effect)
        effect.sigma = radius;
}

export default class FrostedBlurExtension extends Extension {
    enable() {
        this._radius = 58;
        this._cornerRadius = 12;
        // Start inactive until Frosted explicitly enables blur via SetBlur(..., true),
        // ensuring Standalone mode stays unblurred even when the extension is installed.
        this._enabled = false;
        this._tracked = new Map();
        this._pendingTitleWatchers = new Map();
        this._signalConnections = [];
        this._dbus = null;
        this._busOwnerId = 0;

        this._dbus = Gio.DBusExportedObject.wrapJSObject(DBUS_IFACE_XML, this);
        this._dbus.export(Gio.DBus.session, DBUS_PATH);
        this._busOwnerId = Gio.bus_own_name(
            Gio.BusType.SESSION,
            DBUS_NAME,
            Gio.BusNameOwnerFlags.REPLACE | Gio.BusNameOwnerFlags.ALLOW_REPLACEMENT,
            null,
            null,
            null
        );

        for (const actor of global.get_window_actors())
            this._inspectActor(actor);

        this._connectSignal(global.window_manager, 'map', (_wm, actor) => {
            this._inspectActor(actor);
        });
        this._connectSignal(global.display, 'window-created', (_display, win) => {
            const actor = win.get_compositor_private();
            if (actor)
                this._inspectActor(actor);
        });
        this._connectSignal(global.display, 'restacked', () => {
            this._scheduleAllZOrderSync();
        });
    }

    disable() {
        for (const [target, id] of this._signalConnections) {
            try {
                target.disconnect(id);
            } catch {
                // Target already disposed.
            }
        }
        this._signalConnections = [];

        for (const actor of [...this._pendingTitleWatchers.keys()])
            this._unwatchPendingActor(actor);
        this._pendingTitleWatchers.clear();

        for (const actor of [...this._tracked.keys()])
            this._untrackActor(actor);
        this._tracked.clear();

        if (this._busOwnerId) {
            Gio.bus_unown_name(this._busOwnerId);
            this._busOwnerId = 0;
        }
        if (this._dbus) {
            this._dbus.unexport();
            this._dbus = null;
        }
    }

    SetBlur(radius, cornerRadius, enabled) {
        this._radius = Math.max(0, Math.min(120, Number(radius) || 0));
        this._cornerRadius = Math.max(0, Math.min(48, Number(cornerRadius) || 0));
        this._enabled = Boolean(enabled);

        for (const actor of global.get_window_actors())
            this._inspectActor(actor);

        for (const entry of this._tracked.values())
            this._applyBlurProps(entry);
    }

    GetStatus() {
        return new GLib.Variant('(bu)', [this._enabled, this._radius]);
    }

    _connectSignal(target, signal, callback) {
        const id = target.connect(signal, callback);
        this._signalConnections.push([target, id]);
    }

    _inspectActor(actor) {
        if (!actor || this._tracked.has(actor))
            return;
        const win = actor.meta_window;
        if (!isFrostedAppWindow(win))
            return;

        if (isFrostedMainWindow(win)) {
            this._unwatchPendingActor(actor);
            this._trackActor(actor, win);
            return;
        }

        // Wait for title assignment if the window mapped before its title was set.
        if (!this._pendingTitleWatchers.has(actor)) {
            const titleId = win.connect('notify::title', () => {
                if (isFrostedMainWindow(win)) {
                    this._unwatchPendingActor(actor);
                    this._trackActor(actor, win);
                }
            });
            const destroyId = actor.connect('destroy', () => {
                this._unwatchPendingActor(actor);
            });
            this._pendingTitleWatchers.set(actor, { win, titleId, destroyId });
        }
    }

    _unwatchPendingActor(actor) {
        const watcher = this._pendingTitleWatchers.get(actor);
        if (!watcher)
            return;
        this._pendingTitleWatchers.delete(actor);
        try {
            watcher.win.disconnect(watcher.titleId);
        } catch {
            // Disposed.
        }
        try {
            actor.disconnect(watcher.destroyId);
        } catch {
            // Disposed.
        }
    }

    _trackActor(actor, win) {
        if (this._tracked.has(actor))
            return;
        const parent = actor.get_parent();
        if (!parent)
            return;

        const effect = new Shell.BlurEffect({
            mode: Shell.BlurMode.BACKGROUND,
            brightness: 1.0,
        });
        setBlurEffectStrength(effect, this._radius);

        const backdrop = new St.Widget({
            reactive: false,
            can_focus: false,
            clip_to_allocation: true,
        });
        backdrop.add_effect_with_name('frosted-bg-blur', effect);
        parent.insert_child_below(backdrop, actor);

        const entry = {
            actor,
            win,
            backdrop,
            effect,
            signals: [],
            idleId: 0,
        };

        const scheduleSync = () => this._scheduleEntrySync(entry);

        entry.signals.push([win, win.connect('position-changed', scheduleSync)]);
        entry.signals.push([win, win.connect('size-changed', scheduleSync)]);
        entry.signals.push([win, win.connect('notify::minimized', scheduleSync)]);
        entry.signals.push([win, win.connect('notify::title', () => {
            if (!isFrostedMainWindow(win))
                this._untrackActor(actor);
        })]);

        entry.signals.push([actor, actor.connect('notify::visible', scheduleSync)]);
        entry.signals.push([actor, actor.connect('destroy', () => {
            this._untrackActor(actor);
        })]);

        this._tracked.set(actor, entry);
        this._applyBlurProps(entry);
    }

    _untrackActor(actor) {
        const entry = this._tracked.get(actor);
        if (!entry)
            return;
        this._tracked.delete(actor);

        if (entry.idleId) {
            GLib.Source.remove(entry.idleId);
            entry.idleId = 0;
        }
        for (const [target, id] of entry.signals) {
            try {
                target.disconnect(id);
            } catch {
                // Already disposed.
            }
        }
        try {
            entry.backdrop.destroy();
        } catch {
            // Already destroyed.
        }
    }

    _scheduleEntrySync(entry) {
        if (entry.idleId)
            return;
        entry.idleId = GLib.idle_add(GLib.PRIORITY_DEFAULT_IDLE, () => {
            entry.idleId = 0;
            if (this._tracked.has(entry.actor))
                this._syncEntry(entry);
            return GLib.SOURCE_REMOVE;
        });
    }

    _scheduleAllZOrderSync() {
        for (const entry of this._tracked.values())
            this._scheduleEntrySync(entry);
    }

    _applyBlurProps(entry) {
        const active = this._enabled && this._radius > 0;
        setBlurEffectStrength(entry.effect, this._radius);
        entry.effect.enabled = active;
        // Note: stock Shell.BlurEffect(BACKGROUND) blurs the actor's paint box;
        // style keeps the widget visually transparent underneath Frosted's own tint layer.
        entry.backdrop.set_style(
            `border-radius: ${this._cornerRadius}px; background-color: rgba(0, 0, 0, 0.004);`
        );
        this._scheduleEntrySync(entry);
    }

    _syncEntry(entry) {
        const { actor, win, backdrop } = entry;
        const active =
            this._enabled &&
            this._radius > 0 &&
            actor.visible &&
            !win.minimized;

        backdrop.visible = active;
        if (!active)
            return;

        const rect = win.get_frame_rect();
        backdrop.set_position(rect.x, rect.y);
        backdrop.set_size(rect.width, rect.height);
        this._syncZOrder(entry);
    }

    _syncZOrder(entry) {
        const parent = entry.actor.get_parent();
        if (!parent)
            return;
        if (entry.backdrop.get_parent() !== parent) {
            if (entry.backdrop.get_parent())
                entry.backdrop.get_parent().remove_child(entry.backdrop);
            parent.insert_child_below(entry.backdrop, entry.actor);
        } else {
            parent.set_child_below_sibling(entry.backdrop, entry.actor);
        }
    }
}
