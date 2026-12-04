"""Write diagnostic text from a game to the session's research log."""

# componentize-py generates this module only for a component. It must be imported while the
# game module loads: the built component has no filesystem, so a first import during a game
# call would trap. Outside a component the import fails and `log` discards the text.
try:
    from wit_world.imports import logging as _host
except ImportError:
    _host = None


def log(text: str) -> bool:
    """Append ``text`` to the session's research log, attributed to the game.

    Call it from any ``Game`` method. The host queues the entry without blocking, and a
    failure never raises: entries have no size or count limit, and the function returns
    ``False`` only when the session's log has already closed. Exports show accepted entries as ``log`` events
    with source ``game``.

    Logging is a side effect outside the deterministic game state. While the host rebuilds a
    lost instance by replaying accepted actions it discards log calls, so a replayed turn does
    not log twice. Outside a component, for example in native unit tests, the call discards
    the text.
    """
    if _host is None:
        return True
    from componentize_py_types import Err

    try:
        _host.log(text)
    except Err:
        return False
    return True
