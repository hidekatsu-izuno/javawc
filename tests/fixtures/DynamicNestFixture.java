import java.lang.reflect.Field;

public final class DynamicNestFixture {
    static {
        DynamicNestProbe.hostInitializations++;
    }

    private int secret = 7;

    public static final class Member {
        public static String touch(Field field, Object receiver) throws Exception {
            boolean allowed = field.canAccess(receiver);
            try {
                int value = field.getInt(receiver);
                field.setInt(receiver, value + 1);
                return allowed + ":" + value + ":" + field.getInt(receiver);
            } catch (IllegalAccessException denied) {
                return allowed + ":denied";
            }
        }

        public static int direct(Object receiver) {
            return ((DynamicNestFixture) receiver).secret;
        }
    }

    public static final class Other {
        static {
            DynamicNestProbe.otherInitializations++;
        }
    }
}
