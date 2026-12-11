package fieldaccess.api;

import fieldaccess.closed.ClosedAnchor;
import fieldaccess.opened.OpenAnchor;

public final class AccessBridge {
    public static Class<?> define(boolean open) throws Exception {
        return open ? OpenAnchor.define() : ClosedAnchor.define();
    }

    public static int readInside(Class<?> type) throws Exception {
        return type.getField("value").getInt(null);
    }
}
