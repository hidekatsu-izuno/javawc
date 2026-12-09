public class ClassLoaderLockProbe {
    private static class Serial extends ClassLoader {
        Serial() {
            super(null);
        }

        Object lock(String name) {
            return getClassLoadingLock(name);
        }

        void link(Class<?> type) {
            resolveClass(type);
        }

        Class<?> initiated(String name) {
            return findLoadedClass(name);
        }

        @Override
        protected Class<?> findClass(String name) throws ClassNotFoundException {
            System.out.println(Thread.holdsLock(getClassLoadingLock(name)));
            throw new ClassNotFoundException(name);
        }
    }

    private static class Rejected extends Serial {
        static final boolean REGISTERED = registerAsParallelCapable();
    }

    private static class Parallel extends ClassLoader {
        static final boolean REGISTERED = registerAsParallelCapable();

        Parallel() {
            super(null);
        }

        Object lock(String name) {
            return getClassLoadingLock(name);
        }
    }

    private static class RegisteredChild extends Parallel {
        static final boolean REGISTERED = registerAsParallelCapable();
    }

    private static class UnregisteredChild extends Parallel {}

    private static final class CustomLock extends Serial {
        private final Object custom = new Object();

        @Override
        protected Object getClassLoadingLock(String name) {
            return custom;
        }
    }

    private static final class Counting extends Serial {
        int calls;

        @Override
        protected Class<?> loadClass(String name, boolean resolve) throws ClassNotFoundException {
            calls++;
            return super.loadClass(name, resolve);
        }
    }

    public static void main(String[] args) throws ClassNotFoundException {
        Serial serial = new Serial();
        System.out.println(serial.lock(null) == serial);
        System.out.println(!Rejected.REGISTERED);
        System.out.println(new Rejected().lock("x") instanceof Rejected);
        System.out.println(Parallel.REGISTERED);
        System.out.println(RegisteredChild.REGISTERED);
        Parallel first = new RegisteredChild();
        Parallel second = new RegisteredChild();
        System.out.println(first.lock("test") == first.lock(new String("test")));
        System.out.println(first.lock("test") != first.lock("another"));
        System.out.println(first.lock("test") != second.lock("test"));
        UnregisteredChild child = new UnregisteredChild();
        System.out.println(child.lock("test") == child);
        try {
            first.lock(null);
        } catch (NullPointerException expected) {
            System.out.println("parallel null name rejected");
        }

        Serial override = new CustomLock();
        for (Serial loader : new Serial[] {serial, override}) {
            try {
                loader.loadClass("test.Unknown");
            } catch (ClassNotFoundException expected) {
                System.out.println(!Thread.holdsLock(loader.lock("test.Unknown")));
            }
        }
        serial.link(String.class);
        try {
            serial.link(null);
        } catch (NullPointerException expected) {
            System.out.println("null class rejected");
        }

        Counting counting = new Counting();
        System.out.println(counting.initiated("java.lang.String") == null);
        counting.loadClass("java.lang.String");
        System.out.println(counting.initiated("java.lang.String") == null);
        System.out.println(Class.forName("java.lang.String", false, counting) == String.class);
        int calls = counting.calls;
        System.out.println(counting.initiated("java.lang.String") == String.class);
        System.out.println(Class.forName("java.lang.String", false, counting) == String.class);
        System.out.println(calls == counting.calls);
        System.out.println(serial.initiated("java.lang.String") == null);
    }
}
