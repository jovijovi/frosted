import Gio from 'gi://Gio';
import GLib from 'gi://GLib';
import Shell from 'gi://Shell';
import St from 'gi://St';
import { Extension } from 'resource:///org/gnome/shell/extensions/extension.js';

const EXTENSION_VERSION = 2;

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
    <method name="GetVersion">
      <arg type="u" direction="out" name="version"/>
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

function getWindowBounds(actor) {
    if (!actor || actor.is_destroyed?.())
        return null;
    const win = actor.meta_window;
    if (win) {
        // Buffer rect includes CSD shadows and borders so nearby shadow updates are caught.
        const rect = win.get_buffer_rect?.() ?? win.get_frame_rect?.();
        if (rect && rect.width > 0 && rect.height > 0)
            return { x: rect.x, y: rect.y, width: rect.width, height: rect.height };
    }
    try {
        const [x, y] = actor.get_transformed_position();
        const [width, height] = actor.get_transformed_size();
        if (width > 0 && height > 0)
            return { x, y, width, height };
    } catch {
        // Actor is being torn down.
    }
    return null;
}

function isActorVisuallyPresent(actor) {
    if (!actor || actor.is_destroyed?.() || !actor.visible)
        return false;
    return !(actor.meta_window?.minimized);
}

function rectsOverlap(a, b, pad = 0) {
    if (!a || !b)
        return false;
    return (
        a.x < b.x + b.width + pad &&
        a.x + a.width > b.x - pad &&
        a.y < b.y + b.height + pad &&
        a.y + a.height > b.y - pad
    );
}

export default class FrostedBlurExtension extends Extension {
    enable() {
        this._radius = 78;
        this._cornerRadius = 12;
        // Start inactive until Frosted explicitly enables blur via SetBlur(..., true),
        // ensuring Standalone mode stays unblurred and incurs zero desktop signal overhead.
        this._enabled = false;
        this._tracked = new Map();
        this._watchedWindows = new Map();
        this._activeSignalConnections = [];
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
            if (this._isBlurWatchActive()) {
                this._watchWindowActor(actor);
                this._onWindowActivity(actor, false);
            }
        });
        this._connectSignal(global.display, 'window-created', (_display, win) => {
            const actor = win.get_compositor_private();
            if (actor) {
                this._inspectActor(actor);
                if (this._isBlurWatchActive())
                    this._watchWindowActor(actor);
            }
        });
        this._connectSignal(global.display, 'restacked', () => {
            for (const entry of this._tracked.values()) {
                this._syncZOrder(entry);
                this._queueEntryRepaint(entry);
            }
        });
    }

    disable() {
        this._teardownActiveWatchers();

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

        this._syncActiveWatchers();
    }

    GetStatus() {
        return new GLib.Variant('(bu)', [this._enabled, this._radius]);
    }

    GetVersion() {
        return new GLib.Variant('(u)', [EXTENSION_VERSION]);
    }

    _connectSignal(target, signal, callback) {
        const id = target.connect(signal, callback);
        this._signalConnections.push([target, id]);
    }

    _isBlurWatchActive() {
        return this._enabled && this._radius > 0 && this._tracked.size > 0;
    }

    /**
     * Attaches desktop-wide window damage/geometry listeners only while Frosted blur is
     * actively running. Detaching them when Frosted is closed or in Standalone mode keeps
     * idle desktop signal overhead at zero.
     */
    _syncActiveWatchers() {
        if (!this._isBlurWatchActive()) {
            this._teardownActiveWatchers();
            return;
        }

        if (this._activeSignalConnections.length === 0) {
            const focusId = global.display.connect('notify::focus-window', () => {
                this._queueAllBackdropRepaints();
            });
            const afterUpdateId = global.stage.connect('after-update', () => {
                for (const entry of this._tracked.values())
                    entry.repaintQueued = false;
            });
            this._activeSignalConnections.push([global.display, focusId]);
            this._activeSignalConnections.push([global.stage, afterUpdateId]);
        }

        for (const actor of global.get_window_actors())
            this._watchWindowActor(actor);
    }

    _teardownActiveWatchers() {
        for (const [target, id] of this._activeSignalConnections) {
            try {
                target.disconnect(id);
            } catch {
                // Already disposed.
            }
        }
        this._activeSignalConnections = [];

        for (const actor of [...this._watchedWindows.keys()])
            this._unwatchWindowActor(actor, false);
        this._watchedWindows.clear();
    }

    /**
     * Watches every window actor while blur is active so partial damage clips (cursor blinks,
     * scrolling panes, hover states, focus rings, window moves/resizes, or Frosted's own
     * WebView repaints) synchronously expand the upcoming frame's redraw clip to the full
     * Frosted backdrop rect. Without this, Shell.BlurEffect(BACKGROUND) blits stale
     * Frosted-overlaid pixels outside the partial damage rect and stamps faint ghost borders.
     */
    _watchWindowActor(actor) {
        if (!actor || actor.is_destroyed?.() || this._watchedWindows.has(actor))
            return;

        const signals = [];
        const record = {
            signals,
            lastBounds: isActorVisuallyPresent(actor) ? getWindowBounds(actor) : null,
        };

        signals.push([actor, actor.connect('damaged', () => {
            this._onWindowActivity(actor, true);
        })]);
        signals.push([actor, actor.connect('notify::visible', () => {
            this._onWindowActivity(actor, false);
        })]);
        signals.push([actor, actor.connect('destroy', () => {
            this._unwatchWindowActor(actor, true);
        })]);

        const win = actor.meta_window;
        if (win) {
            const onGeomChange = () => this._onWindowActivity(actor, false);
            signals.push([win, win.connect('position-changed', onGeomChange)]);
            signals.push([win, win.connect('size-changed', onGeomChange)]);
            signals.push([win, win.connect('notify::minimized', onGeomChange)]);
        }

        this._watchedWindows.set(actor, record);
    }

    _unwatchWindowActor(actor, repaintOverlapping) {
        const record = this._watchedWindows.get(actor);
        if (!record)
            return;
        this._watchedWindows.delete(actor);

        for (const [target, id] of record.signals) {
            try {
                target.disconnect(id);
            } catch {
                // Already disposed.
            }
        }

        if (repaintOverlapping && record.lastBounds && this._isBlurWatchActive())
            this._queueOverlappingRepaints(record.lastBounds, null);
    }

    _onWindowActivity(srcActor, ignoreIfHidden) {
        if (!this._isBlurWatchActive() || !srcActor || srcActor.is_destroyed?.())
            return;

        const record = this._watchedWindows.get(srcActor);
        const prevBounds = record?.lastBounds ?? null;
        const present = isActorVisuallyPresent(srcActor);

        if (ignoreIfHidden && !present) {
            // Skip damage bursts from windows hidden on other workspaces or minimized.
            if (record)
                record.lastBounds = null;
            return;
        }

        const nextBounds = present ? getWindowBounds(srcActor) : null;
        if (record)
            record.lastBounds = nextBounds;

        for (const entry of this._tracked.values()) {
            if (!entry.backdrop.visible || entry.repaintQueued)
                continue;

            if (srcActor === entry.actor) {
                this._queueEntryRepaint(entry);
                continue;
            }

            const backdropRect = entry.win.get_frame_rect();
            // Repaint if either the previous or current bounds intersect F + radius so a
            // window snapping/shrinking/hiding out of Frosted also heals its old footprint.
            if (
                rectsOverlap(prevBounds, backdropRect, this._radius) ||
                rectsOverlap(nextBounds, backdropRect, this._radius)
            ) {
                this._queueEntryRepaint(entry);
            }
        }
    }

    _queueOverlappingRepaints(boundsA, boundsB) {
        for (const entry of this._tracked.values()) {
            if (!entry.backdrop.visible || entry.repaintQueued)
                continue;
            const backdropRect = entry.win.get_frame_rect();
            if (
                rectsOverlap(boundsA, backdropRect, this._radius) ||
                rectsOverlap(boundsB, backdropRect, this._radius)
            ) {
                this._queueEntryRepaint(entry);
            }
        }
    }

    _queueEntryRepaint(entry) {
        if (!entry.backdrop.visible || entry.repaintQueued)
            return;
        entry.repaintQueued = true;
        entry.effect.queue_repaint();
    }

    _queueAllBackdropRepaints() {
        if (!this._isBlurWatchActive())
            return;
        for (const entry of this._tracked.values())
            this._queueEntryRepaint(entry);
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
            repaintQueued: false,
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
        this._syncActiveWatchers();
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

        this._syncActiveWatchers();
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
        entry.repaintQueued = false;
        this._queueEntryRepaint(entry);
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
