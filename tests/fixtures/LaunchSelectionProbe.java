// Compile once with --release 8 so launcher rules are independent of classfile version.
public class LaunchSelectionProbe {
    public static class Traditional {
        static { System.out.println("base initialized"); }
        public static void main(String[] args) { System.out.println("traditional " + args[1]); }
    }

    public static class InheritedStatic extends Traditional {
        static { System.out.println("subclass initialized"); }
    }

    public static class Instance {
        static { System.out.println("instance initialized"); }
        protected Instance() { System.out.println("constructed " + label()); }
        String label() { return "base"; }
        protected void main(String[] args) {
            System.out.println(label() + " " + args.length + " " + args[1]);
        }
    }

    public static class Inherited extends Instance {
        static { System.out.println("child initialized"); }
        String label() { return "child"; }
    }

    public static class Local extends Instance {
        void main() { System.out.println("local"); }
    }

    public static class Mixed {
        static void main() { System.out.println("static"); }
        void main(String[] args) { System.out.println("instance " + args[0]); }
    }

    public static class Overload {
        void main() { System.out.println("no arguments"); }
        void main(String... args) { System.out.println("varargs " + args[1]); }
    }

    public interface DefaultEntry {
        default void main(String[] args) { System.out.println("default " + args[0]); }
    }

    public static class ViaInterface implements DefaultEntry {}

    public static class Hidden {
        private Hidden() {}
        void main() { System.out.println("inaccessible constructor"); }
    }

    public static class ReturnType {
        public static int main(String[] args) { return 1; }
        void main() { System.out.println("fallback"); }
    }

    public static class NonPublic {
        static void main(String[] args) { System.out.println("package " + args[0]); }
    }
    public static class WrongReturn {
        public static int main(String[] args) { return 1; }
    }

    public static class PublicInstance {
        public void main(String[] args) { System.out.println("instance " + args[1]); }
    }

    public static class NeedsArgument {
        NeedsArgument(int x) {}
        public void main(String[] args) {}
    }

    public abstract static class AbstractInstance {
        static { System.out.println("abstract initialized"); }
        public void main(String[] args) {}
    }

    public abstract static class AbstractStatic {
        public static void main(String[] args) { System.out.println("static"); }
    }
}
