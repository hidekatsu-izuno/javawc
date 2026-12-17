@SuppressWarnings("removal")
public class LangCoreProbe extends SecurityManager {
    enum Token {
        A, B;
        boolean cannotClone() {
            try { super.clone(); return false; }
            catch (CloneNotSupportedException expected) { return true; }
        }
    }
    Class<?>[] context() { return getClassContext(); }

    public static void main(String[] args) throws Exception {
        Class<?>[] frames = new LangCoreProbe().context();
        System.out.println(frames[0] == LangCoreProbe.class);
        System.out.println(frames[1] == LangCoreProbe.class);
        System.out.println(Token.A.cannotClone());
        for (Class<?> type : new Class<?>[]{Object.class, Enum.class, Thread.class}) {
            java.lang.reflect.Method clone = type.getDeclaredMethod("clone");
            System.out.println(java.util.Arrays.toString(clone.getExceptionTypes()));
        }
        System.out.println(Token.A.equals(Token.A));
        System.out.println(Token.A.equals(Token.B));
        System.out.println(Token.A.hashCode() == System.identityHashCode(Token.A));
        System.out.println(Enum.class.getDeclaredMethod("finalize").getModifiers());
        System.out.println(Enum.class.getDeclaredMethod("clone").getModifiers());
        int[] nums = {1, 2, 3};
        System.class.getDeclaredMethod("arraycopy", Object.class, int.class, Object.class,
                int.class, int.class).invoke(null, nums, 0, nums, 1, 2);
        System.out.println(nums[2]);
        System.out.println(System.class.getDeclaredMethod("identityHashCode", Object.class)
                .invoke(null, Token.B).equals(Token.B.hashCode()));
        Exception cause = new Exception("cause");
        System.out.println(new IllegalCallerException(cause).getMessage());
        System.out.println(new IllegalCallerException("caller", cause).getCause() == cause);
        System.out.println(new SecurityException(cause).getMessage());
        System.out.println(new SecurityException("security", cause).getCause() == cause);
        System.out.println(new WrongThreadException(cause).getMessage());
        System.out.println(new WrongThreadException("thread", cause).getCause() == cause);
        NullPointerException e = new NullPointerException("message");
        System.out.println(e.fillInStackTrace() == e);
        System.out.println(e.getMessage());
    }
}
