package fieldaccess.api;

import fieldaccess.closed.ClosedAnchor;
import fieldaccess.opened.OpenAnchor;
import java.lang.reflect.Field;

public final class AccessBridge {
    protected static final class ProtectedNested {
        public static int value = 41;
    }

    public static Field protectedNestedField() throws NoSuchFieldException {
        return ProtectedNested.class.getField("value");
    }

    public static Class<?> define(boolean open) throws Exception {
        return open ? OpenAnchor.define() : ClosedAnchor.define();
    }

    public static int readInside(Class<?> type) throws Exception {
        return type.getField("value").getInt(null);
    }
}
