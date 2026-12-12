public class InitializationTraceProbe {
    static class Recursive {
        static int value = read();
        static int read() {
            System.out.println("recursive " + Recursive.value);
            throw new IllegalStateException("not ready");
        }
    }

    static class Parent {
        static int value = Child.read();
    }

    static class Child extends Parent {
        static int value = fail();
        static int read() { return value; }
        static int fail() { throw new AssertionError("nested"); }
    }

    static class Explicit {
        static int value = fail();
        static int fail() { throw new IllegalArgumentException("loader"); }
    }

    static void lookup(int mode, String name) throws Exception {
        switch (mode) {
            case 0: Class.forName("InitializationTraceProbe$Recursive"); break;
            case 1: Class.forName(name); break;
            case 2: Class.forName("InitializationTraceProbe$Explicit", true,
                                  InitializationTraceProbe.class.getClassLoader()); break;
            case 3: Class.forName("MissingLiteral"); break;
            case 4: Class.forName(name, false, InitializationTraceProbe.class.getClassLoader()); break;
            default: Class.forName(null);
        }
    }

    static void dump(Throwable failure) {
        System.out.println(failure.getClass().getName());
        for (StackTraceElement frame : failure.getStackTrace()) {
            if (frame.getClassName().equals("java.lang.Class")
                    || frame.getClassName().startsWith("InitializationTraceProbe")) {
                System.out.println(frame);
                System.out.println(frame.isNativeMethod());
            }
        }
    }

    public static void main(String[] args) {
        String[] names = {"", "InitializationTraceProbe$Parent", "", "", "MissingName", ""};
        for (int i = 0; i < names.length; i++) {
            for (int attempt = 0; attempt < 2; attempt++) {
                try {
                    lookup(i, names[i]);
                } catch (Throwable t) {
                    dump(t);
                    if (t.getCause() != null) dump(t.getCause());
                }
            }
        }
    }
}
