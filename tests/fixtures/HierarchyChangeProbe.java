package hierarchy;

class Base {}
class Parent {}
interface Face {}
class FrozenChild extends Base {}
class ChangedParent extends Parent {}
class ChangedFace implements Face {}
class First extends Second {}
class Second {}
class MethodBase {
    protected String text(String s) { return s; }
    int local() { return 1; }
    private int hidden() { return 2; }
    static int shared() { return 3; }
}
class Intermediate extends MethodBase {}
class OverridesFinal extends Intermediate {
    static { System.out.println("unexpected initialization"); }
    public String text(String s) { return "child"; }
}
class OverridesLocal extends MethodBase {
    int local() { return 4; }
}
class Independent extends MethodBase {
    int hidden() { return 5; }
    static int shared() { return 6; }
    String text(int n) { return "overloaded"; }
}
class SeparatePackage extends external.Foreign {
    int local() { return 7; }
}
// The test replaces notice with notify in the class file after compilation.
class ObjectOverride { public native void notice(); }
interface InterfaceOverride { void notice(); }
class SealedParent {}
interface SealedFace {}
class Unlisted extends SealedParent {}
class UnlistedImplementation implements SealedFace {}

public class HierarchyChangeProbe {
    static void describe(LinkageError error) {
        System.out.println(error + " cause=" + error.getCause());
    }

    public static void main(String[] args) throws Exception {
        System.out.println("started");
        for (String name : args) {
            try { Class.forName("hierarchy." + name); }
            catch (LinkageError error) { describe(error); }
            try { HierarchyChangeProbe.class.getClassLoader().loadClass("hierarchy." + name); }
            catch (LinkageError error) { describe(error); }
        }
        try { new FrozenChild(); }
        catch (LinkageError error) { describe(error); }
        try { System.out.println(ChangedParent.class); }
        catch (LinkageError error) { describe(error); }
        try { new ChangedFace(); }
        catch (LinkageError error) { describe(error); }
        try { new First(); }
        catch (LinkageError error) { describe(error); }
        try { System.out.println(OverridesFinal.class); }
        catch (LinkageError error) { describe(error); }
        try { new OverridesLocal(); }
        catch (LinkageError error) { describe(error); }
        Independent valid = new Independent();
        System.out.println(valid.hidden() + ":" + Independent.shared() + ":" + valid.text(1));
        System.out.println(new SeparatePackage().local());
        System.out.println("finished");
    }
}
