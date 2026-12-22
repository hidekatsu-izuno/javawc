// Repackage the same classes with different Main-Class manifest entries.
public class InheritedMainProbe {
    static int mark(String value) {
        System.out.println(value);
        return 1;
    }
}
class StaticBase {
    static int init = InheritedMainProbe.mark("static base");
    public static void main(String[] args) { System.out.println(args[0]); }
}
class StaticChild extends StaticBase {
    static int init = InheritedMainProbe.mark("static child");
}
class InstanceBase {
    static int init = InheritedMainProbe.mark("instance base");
    InstanceBase() { System.out.println("instance constructor"); }
    public void main(String[] args) { System.out.println(args[0]); }
}
class InstanceChild extends InstanceBase {
    static int init = InheritedMainProbe.mark("instance child");
    InstanceChild() { System.out.println("child constructor"); }
}
class NoConstructor extends InstanceBase {
    NoConstructor(int n) {}
}
abstract class AbstractChild extends InstanceBase {}
interface MainDefault {
    int INIT = InheritedMainProbe.mark("interface");
    default void main(String[] args) { System.out.println("default " + args[0]); }
}
class DefaultChild implements MainDefault {
    static int init = InheritedMainProbe.mark("default child");
}
class PrivateBase {
    private void main(String[] args) { System.out.println("private " + args[0]); }
}
class HiddenChild extends PrivateBase implements MainDefault {
    public static void main() { System.out.println("fallback"); }
}
class InvalidBase {
    public static int main(String[] args) { return 1; }
}
class InvalidChild extends InvalidBase {}
interface InvalidDefault {
    default String main(String[] args) { return "wrong return"; }
}
class InvalidImplementation implements InvalidDefault {}

// Replace both interfaces after compilation to exercise binary evolution.
interface UpdatedMain {}
class ConflictingMain implements MainDefault, UpdatedMain {
    ConflictingMain() {
        System.out.println("constructed");
        Thread.setDefaultUncaughtExceptionHandler((t, e) -> System.out.println(e));
    }
}
interface UpdatedBase {}
class ReabstractedMain implements UpdatedBase {
    ReabstractedMain() {
        System.out.println("constructed");
        Thread.setDefaultUncaughtExceptionHandler((t, e) -> System.out.println(e));
    }
}
class UncaughtConflict implements MainDefault, UpdatedMain {}
class UncaughtReabstraction implements UpdatedBase {}

class MainContainer {
    class Inner extends InstanceBase {
        Inner() { throw new AssertionError("unexpected construction"); }
    }
    abstract class AbstractInner extends InstanceBase {}
    static class Nested extends InstanceBase {}
    class OwnMain {
        void main() { throw new AssertionError("unexpected invocation"); }
    }
}
