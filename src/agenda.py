"""Short-lived bridge to Cinnamon's Evolution Data Server introspection bindings."""
import datetime as dt
import json
import gi

gi.require_version("ECal", "2.0")
gi.require_version("EDataServer", "1.2")
gi.require_version("ICalGLib", "3.0")
from gi.repository import ECal, EDataServer as EDS, GLib, ICalGLib


def local(value):
    zone = value.get_timezone()
    if zone and not value.is_date():
        return dt.datetime.fromtimestamp(value.as_timet_with_zone(zone))
    return dt.datetime(value.get_year(), value.get_month(), value.get_day(),
                       value.get_hour(), value.get_minute(), value.get_second())


def append_event(events, start, component, begin, finish):
    status = component.get_first_property(ICalGLib.PropertyKind.STATUS_PROPERTY)
    if status and status.get_status() == ICalGLib.PropertyStatus.CANCELLED:
        return True
    at, until = local(begin), local(finish)
    for index in range(7):
        day = start + dt.timedelta(days=index)
        if at < day + dt.timedelta(days=1) and (until > day or at == day):
            label = "Seharian" if begin.is_date() else ("Berlanjut" if at < day else at.strftime("%H:%M"))
            events.append([day.date().isoformat(), label, (component.get_summary() or "Acara")[:180]])
    return True


def read():
    registry = EDS.SourceRegistry.new_sync(None)
    today = dt.date.today()
    start = dt.datetime.combine(today, dt.time())
    end = start + dt.timedelta(days=7)
    events = []
    found = failed = offline = False

    def collect(component, begin, finish, *_):
        return append_event(events, start, component, begin, finish)

    for source in registry.list_enabled(EDS.SOURCE_EXTENSION_CALENDAR):
        parent = registry.find_extension(source, EDS.SOURCE_EXTENSION_COLLECTION)
        if not parent or parent.get_extension(EDS.SOURCE_EXTENSION_COLLECTION).get_backend_name() != "google":
            continue
        found = True
        try:
            client = ECal.Client.connect_sync(source, ECal.ClientSourceType.EVENTS, 2, None)
            offline |= not client.get_online()
            client.generate_instances_sync(int(start.timestamp()), int(end.timestamp()), None, collect, None)
        except GLib.Error:
            failed = True
    state = "error" if failed else ("offline" if offline else "ready" if found else "unlinked")
    return dict(state=state, events=sorted(events))


if __name__ == "__main__":
    print(json.dumps(read()))
