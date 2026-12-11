package fieldaccess.parent;

import java.lang.reflect.Field;

public class DynamicFieldAccessTarget {
    public static int shared = 14;
    protected static int inheritedShared = 15;
    protected int inherited = 8;
    int regional = 9;
    private int secret = 19;

    public int readOwnPrivate() throws Exception {
        Field field = DynamicFieldAccessTarget.class.getDeclaredField("secret");
        return field.canAccess(this) ? field.getInt(this) : -1;
    }
}
