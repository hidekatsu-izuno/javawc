public final class ClassNewInstanceProbe {
    static final class Good {
        Good() { System.out.println("constructor"); }
    }

    static final class Throws {
        Throws() throws Exception { throw new Exception("unwrapped"); }
    }

    static final class NoDefault {
        NoDefault(int ignored) {}
    }

    static abstract class AbstractType {}

    @SuppressWarnings("deprecation")
    public static void main(String[] args) throws Exception {
        Class<? extends Good> type = Good.class;
        System.out.println(type.newInstance().getClass() == type);
        attempt(Throws.class);
        attempt(NoDefault.class);
        attempt(AbstractType.class);
        attempt(int.class);
        attempt(Class.class);
        attempt(HiddenConstructor.class);
        attempt(null);
    }

    @SuppressWarnings("deprecation")
    private static void attempt(Class<?> type) throws Exception {
        try {
            type.newInstance();
            throw new AssertionError("Expected construction failure");
        } catch (InstantiationException expected) {
            Throwable cause = expected.getCause();
            System.out.println(expected.getClass().getName() + " " + (cause == null ? null : cause.getClass().getName()));
        } catch (IllegalAccessException | NullPointerException expected) {
            System.out.println(expected.getClass().getName());
        } catch (Exception expected) {
            System.out.println(expected.getMessage());
        }
    }
}

final class HiddenConstructor {
    private HiddenConstructor() {}
}
