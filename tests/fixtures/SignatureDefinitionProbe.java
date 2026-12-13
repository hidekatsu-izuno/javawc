package launch;

class Base {}
class Arg extends Base {}

class BrokenEntry {
    static { System.out.println("initialized"); }
    public Arg[] field;
    public BrokenEntry(Arg value) {}
    public void unused(Arg[] values) {}
    public static void main(String[] args) { System.out.println("started"); }
}

public class SignatureDefinitionProbe {
    public static void main(String[] args) throws Exception {
        // Resolution errors can be observed repeatedly and must not initialize the class.
        for (int i = 0; i < 2; i++) {
            try { BrokenEntry.class.getMethod("main", String[].class); }
            catch (LinkageError e) { System.out.println(e + " cause=" + e.getCause()); }
            try { BrokenEntry.class.getDeclaredConstructors(); }
            catch (LinkageError e) { System.out.println(e + " cause=" + e.getCause()); }
            try { BrokenEntry.class.getField("field"); }
            catch (LinkageError e) { System.out.println(e + " cause=" + e.getCause()); }
        }
    }
}
