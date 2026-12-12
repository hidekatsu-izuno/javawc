public class BootMainProbe {
    private static long main(String[] args) {
        System.out.println("array " + args.length + " " + args[0]);
        return 42L;
    }

    public static void main() {
        throw new AssertionError();
    }

    public static class NoArgs {
        private static String main() {
            System.out.println("no arguments");
            return "ignored";
        }
    }

    public static class Instance {
        static {
            System.out.println("initialized before receiver check");
        }

        public void main(String[] args) {
            System.out.println("unexpected receiver");
        }

        public static void main() {
            System.out.println("unexpected fallback");
        }
    }

    public static class Broken {
        static {
            fail();
        }

        private static void fail() {
            throw new IllegalStateException("initializer before receiver check");
        }

        public void main(String[] args) {
            throw new AssertionError("unexpected invocation");
        }
    }

    public static class Base {
        public static void main(String[] args) {
            System.out.println("unexpected inherited method");
        }
    }

    public static class Inherited extends Base {
        static {
            System.out.println("unexpected initialization");
        }
    }
}
