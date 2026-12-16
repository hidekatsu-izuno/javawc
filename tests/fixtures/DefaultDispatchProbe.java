package app;

interface Left { default String value() { return "left"; } }
interface Right {}
interface Old { default String value() { return "old"; } }
class Both implements Left, Right {}
class Fixed extends Both { public String value() { return "fixed"; } }
class Single implements Old {}

interface A { default int f(int i) { return i + 1; } }
interface B {}
interface C extends A {}
interface D extends B {}
interface Other extends A {}
class Diamond implements C, Other {}
class Back implements B, A {}
class Indirect implements D, C {}
class Super implements A {}
class Sub extends Super implements B {}
interface Re extends A {}
class ReImpl implements Re {}
class Foo { public int f(int i) { return 4; } }
class Bar extends Foo {}

interface Required { int f(int i); }
class ProtectedBase { public int f(int i) { return 10; } }
class PackageBase { public int f(int i) { return 20; } }
class PrivateBase { public int f(int i) { return 30; } }
class StaticBase { public int f(int i) { return 40; } }
class ProtectedChild extends ProtectedBase implements A {}
class PackageChild extends PackageBase implements A {}
class PrivateChild extends PrivateBase implements A {}
class MissingChild extends PrivateBase implements Required {}
class RestrictedChild extends PackageBase implements Required {}
class StaticChild extends StaticBase implements A {}
class Restored extends PrivateChild { public int f(int i) { return 50; } }

class IndependentCaller {
    static void call(A obj) {
        try { System.out.println(obj.f(3)); }
        catch (LinkageError e) { DefaultDispatchProbe.report(e); }
    }
}

public class DefaultDispatchProbe {
    private static boolean trace;

    static void report(LinkageError error) {
        System.out.println(error);
        if (trace) System.out.println(error.getStackTrace()[0]);
    }

    static void call(A obj) {
        try { System.out.println(obj.f(3)); }
        catch (LinkageError e) { DefaultDispatchProbe.report(e); }
    }

    static void test(Both obj) {
        try { System.out.println(obj.value()); }
        catch (LinkageError e) { DefaultDispatchProbe.report(e); }
        try { System.out.println(((Left) obj).value()); }
        catch (LinkageError e) { DefaultDispatchProbe.report(e); }
    }

    public static void main(String[] args) {
        trace = args.length > 0;
        test(new Both());
        test(new Fixed());
        Single single = new Single();
        try { System.out.println(single.value()); }
        catch (LinkageError e) { DefaultDispatchProbe.report(e); }
        try { System.out.println(((Old) single).value()); }
        catch (LinkageError e) { DefaultDispatchProbe.report(e); }
        System.out.println(new Diamond().f(41));
        try { System.out.println(new Back().f(0)); }
        catch (LinkageError e) { DefaultDispatchProbe.report(e); }
        try { System.out.println(new Indirect().f(0)); }
        catch (LinkageError e) { DefaultDispatchProbe.report(e); }
        try { System.out.println(new Sub().f(0)); }
        catch (LinkageError e) { DefaultDispatchProbe.report(e); }
        try { System.out.println(new ReImpl().f(0)); }
        catch (LinkageError e) { DefaultDispatchProbe.report(e); }
        try { System.out.println(((Re) new ReImpl()).f(0)); }
        catch (LinkageError e) { DefaultDispatchProbe.report(e); }
        try { System.out.println(((A) new ReImpl()).f(0)); }
        catch (LinkageError e) { DefaultDispatchProbe.report(e); }
        try { System.out.println(new Bar().f(0)); }
        catch (LinkageError e) { DefaultDispatchProbe.report(e); }
        call(new ProtectedChild());
        call(new PackageChild());
        call(new PrivateChild());
        call(new StaticChild());
        call(new Restored());
        // This class already resolved A.f through the throwing stub on ReImpl.
        // The other caller has its own constant pool and starts unresolved.
        IndependentCaller.call(new ProtectedChild());
        IndependentCaller.call(new ProtectedChild());
        IndependentCaller.call(new PackageChild());
        IndependentCaller.call(new PrivateChild());
        IndependentCaller.call(new Restored());
        IndependentCaller.call(new ProtectedChild());
        Required required = new MissingChild();
        try { System.out.println(required.f(3)); }
        catch (LinkageError e) { DefaultDispatchProbe.report(e); }
        // A missing implementation leaves the symbolic reference unresolved.
        required = new RestrictedChild();
        try { System.out.println(required.f(3)); }
        catch (LinkageError e) { DefaultDispatchProbe.report(e); }
        // Same-package class calls still have access to these methods.
        System.out.println(new ProtectedChild().f(3));
        System.out.println(new PackageChild().f(3));
    }
}
