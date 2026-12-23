// Cinnamon owns only the panel item. The GTK process owns media and the dashboard.
const Applet = imports.ui.applet;
const PopupMenu = imports.ui.popupMenu;
const {Gio, GLib, St} = imports.gi;

class Lunette extends Applet.TextIconApplet {
    constructor(metadata, orientation, height, instance) {
        super(orientation, height, instance);
        this.setAllowedLayout(Applet.AllowedLayout.BOTH);
        this.set_show_label_in_vertical_panels(false);
        this._binary = GLib.build_filenamev([metadata.path, 'lunette']);
        this._pending = false;
        this.set_applet_icon_path(GLib.build_filenamev([metadata.path, 'mimi.svg']));
        this._levels = [];
        this._meter = new St.DrawingArea({width: 35 * global.ui_scale, height: 18 * global.ui_scale});
        this._meter.connect('repaint', area => this._draw(area));
        this.actor.add_actor(this._meter);
        this._mappedId = this.actor.connect('notify::mapped', () => this._visibility());
        this._render('');
        const edit = new PopupMenu.PopupSwitchMenuItem('Mode edit panel · seret applet',
            global.settings.get_boolean('panel-edit-mode'));
        edit.connect('toggled', item => global.settings.set_boolean('panel-edit-mode', item.state));
        this._editId = global.settings.connect('changed::panel-edit-mode', () =>
            edit.setToggleState(global.settings.get_boolean('panel-edit-mode')));
        this._applet_context_menu.addMenuItem(edit);
        const reset = new PopupMenu.PopupMenuItem('Reset posisi mengambang ke tengah atas');
        reset.connect('activate', () => {
            if (this._remote && this._remote.has_action('center'))
                this._remote.activate_action('center', null);
        });
        this._applet_context_menu.addMenuItem(reset);
        this._lease = Gio.bus_own_name(Gio.BusType.SESSION, 'io.github.lunette.Cinnamon',
            Gio.BusNameOwnerFlags.NONE, null, null, null);
        this._watch = Gio.bus_watch_name(Gio.BusType.SESSION, 'io.github.lunette.Desktop',
            Gio.BusNameWatcherFlags.NONE, (bus, name, owner) => this._attach(bus, owner),
            () => this._detach());
    }

    _render(title) {
        this._title = title;
        const chars = Array.from(title);
        this._meter.visible = !!title && this._levels.length === 7;
        this.set_applet_label(chars.length > 24 ? chars.slice(0, 23).join('') + '…' : title);
        this.set_applet_tooltip(title || 'Lunette · klik untuk membuka');
    }

    _visibility() {
        if (this._remote && this._remote.has_action('meter-visible'))
            this._remote.activate_action('meter-visible', new GLib.Variant('b', this.actor.mapped));
    }

    _draw(area) {
        const cr = area.get_context();
        try {
            const [width, height] = area.get_surface_size();
            const step = width / 7;
            const radius = Math.min(step * 0.31, height / 4);
            for (let i = 0; i < 7; ++i) {
                const v = Math.min(1, Math.max(0, (this._levels[i] || 0) / 20));
                const x = step * (i + 0.5);
                const half = (height / 2 - radius) * v;
                const t = i / 6;
                cr.setSourceRGBA(0.96 - 0.30 * t, 0.72 + 0.08 * t, 0.84 + 0.14 * t, 1);
                cr.arc(x, height / 2 - half, radius, Math.PI, 2 * Math.PI);
                cr.arc(x, height / 2 + half, radius, 0, Math.PI);
                cr.closePath();
                cr.fill();
            }
        } finally {
            cr.$dispose();
        }
    }

    _updateBands(value) {
        this._levels = value ? value.deep_unpack() : [];
        this._meter.visible = !!this._title && this._levels.length === 7;
        if (this._meter.visible && this.actor.mapped) this._meter.queue_repaint();
    }

    _attach(bus, owner) {
        this._detach();
        const remote = Gio.DBusActionGroup.get(bus, owner, '/io/github/lunette/Panel');
        this._remote = remote;
        const refresh = () => {
            const track = remote.get_action_state('track');
            this._render(track ? track.deep_unpack() : '');
            this._updateBands(remote.get_action_state('bands'));
            this._visibility();
            if (this._pending && remote.has_action('toggle')) this.on_applet_clicked();
        };
        this._panelSignals = [
            remote.connect('action-added', refresh),
            remote.connect('action-state-changed', (_, name, value) => {
                if (name === 'bands') this._updateBands(value);
                if (name === 'track') this._render(value.deep_unpack());
            })
        ];
        remote.list_actions();
        refresh();
    }

    _detach() {
        if (this._remote) {
            for (const id of this._panelSignals) this._remote.disconnect(id);
            this._remote = null;
        }
        this._render('');
    }

    on_applet_clicked() {
        if (!this._remote || !this._remote.has_action('toggle')) {
            this._pending = true;
            if (!this._remote) {
                try {
                    Gio.Subprocess.new([this._binary], Gio.SubprocessFlags.NONE);
                } catch (err) {
                    this._pending = false;
                    this.set_applet_tooltip('Jalankan install-applet.sh lagi untuk memperbaiki Lunette');
                    global.logError(err);
                }
            }
            return;
        }
        this._pending = false;
        const [x, y] = this.actor.get_transformed_position();
        const [w, h] = this.actor.get_transformed_size();
        const scale = global.ui_scale || 1;
        this._remote.activate_action('toggle', new GLib.Variant('(ii)', [
            Math.round((x + w / 2) / scale), Math.round((y + h / 2) / scale)
        ]));
    }

    on_applet_removed_from_panel() {
        global.settings.disconnect(this._editId);
        this.actor.disconnect(this._mappedId);
        Gio.bus_unwatch_name(this._watch);
        Gio.bus_unown_name(this._lease);
        this._detach();
    }
}

function main(metadata, orientation, panelHeight, instanceId) {
    return new Lunette(metadata, orientation, panelHeight, instanceId);
}
