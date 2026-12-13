package reflectlink;

class Absent {}
class OtherAbsent {}
class Checked extends Exception {}

public class ReflectionLinkageProbe {
    public static class Methods {
        static { System.out.println("unexpected initialization"); }
        public void ok() {}
        public Absent[][] bad() { return null; }
        public int intact;
    }
    public static class Child extends Methods {
        public void own() {}
    }
    public static class Hidden {
        public void ok() {}
        private void bad(Absent value) {}
    }
    public static class Exceptions {
        public void bad() throws Checked {}
    }
    public static class Constructors {
        public Constructors() {}
        private Constructors(Absent value) {}
    }
    public static class Fields {
        public int ok;
        public Absent bad;
        public void intact() {}
    }
    public static class NamedOnly {
        public void chosen() {}
        public void unrequested(Absent arg) {}
    }
    public interface Contract {
        void broken(Absent value);
    }
    public abstract static class Implementor implements Contract {
        public void own() {}
    }
    public static class Generic {
        public java.util.List<Absent> values;
        public java.util.List<Absent> values() { return null; }
    }
    public static class FieldChild extends Fields {
        public int own;
    }
    public static class MissingThrows {
        public MissingThrows() {}
        public MissingThrows(int value) throws Checked {}
    }
    public static class Overloads {
        public Overloads() {}
        public Overloads(int n, String text) throws java.io.IOException {}
        public Overloads(int n, Object value) {}
        private Overloads(String text) {}
        public int[] read(String text, int n) throws java.io.IOException { return null; }
    }
    public interface Healthy {
        default void fromInterface() {}
    }
    public interface SecondContract {
        void other(OtherAbsent value);
    }
    public static class Parent {
        public void fromClass() {}
    }
    public abstract static class Combined extends Parent implements Healthy, Contract {
        public void local() {}
    }
    public abstract static class Reversed extends Parent implements Contract, Healthy {}
    public abstract static class Split extends Implementor implements SecondContract {}
    public static class DefaultParent implements Healthy {}
    public abstract static class InheritedDefault extends DefaultParent implements Contract {}
    public static void main(String[] args) throws Exception {
        for (int i = 0; i < 45; i++) {
            try {
                switch (i) {
                    case 0: Methods.class.getDeclaredMethods(); break;
                    case 1: Methods.class.getMethods(); break;
                    case 2: Methods.class.getDeclaredMethod("ok"); break;
                    case 3: Methods.class.getMethod("absent"); break;
                    case 4: Methods.class.getField("intact"); break;
                    case 5: Hidden.class.getDeclaredMethod("ok"); break;
                    case 6: Hidden.class.getMethod("ok"); break;
                    case 7: Hidden.class.getMethods(); break;
                    case 8: Exceptions.class.getDeclaredMethods(); break;
                    case 9: Constructors.class.getDeclaredConstructor(); break;
                    case 10: Constructors.class.getConstructors(); break;
                    case 11: Fields.class.getDeclaredField("ok"); break;
                    case 12: Fields.class.getFields(); break;
                    case 13: Fields.class.getDeclaredMethod("intact"); break;
                    case 14: Child.class.getMethod("own"); break;
                    case 15: Child.class.getMethod("ok"); break;
                    case 16: Child.class.getMethods(); break;
                    case 17: Child.class.getDeclaredMethods(); break;
                    case 18: NamedOnly.class.getDeclaredMethod("chosen"); break;
                    case 19: Implementor.class.getMethod("own"); break;
                    case 20: Implementor.class.getMethods(); break;
                    case 21: Generic.class.getDeclaredFields(); break;
                    case 22: Generic.class.getDeclaredMethods(); break;
                    case 23: FieldChild.class.getField("own"); break;
                    case 24: FieldChild.class.getField("ok"); break;
                    case 25: Constructors.class.getDeclaredConstructors(); break;
                    case 26: MissingThrows.class.getConstructor(); break;
                    case 27: MissingThrows.class.getDeclaredConstructors(); break;
                    case 28: Overloads.class.getConstructor((Class<?>[]) null); break;
                    case 29: Overloads.class.getDeclaredConstructor(String.class); break;
                    case 30: Overloads.class.getConstructor(String.class); break;
                    case 31:
                        if (Overloads.class.getConstructor(int.class, String.class)
                                .getParameterTypes()[1] != String.class) throw new AssertionError();
                        break;
                    case 32: Overloads.class.getConstructor(int.class, int.class); break;
                    case 33:
                        if (Overloads.class.getMethod("read", String.class, int.class)
                                .getReturnType() != int[].class) throw new AssertionError();
                        break;
                    case 34: Combined.class.getMethod("local"); break;
                    case 35: Combined.class.getMethod("fromClass"); break;
                    case 36: Combined.class.getMethod("fromInterface"); break;
                    case 37: Combined.class.getMethod("toString"); break;
                    case 38: Reversed.class.getMethod("fromClass"); break;
                    case 39: Reversed.class.getMethod("fromInterface"); break;
                    case 40: Split.class.getMethod("own"); break;
                    case 41: Split.class.getMethod("notHere"); break;
                    case 42: Split.class.getMethods(); break;
                    case 43: Split.class.getDeclaredMethods(); break;
                    case 44: InheritedDefault.class.getMethod("fromInterface"); break;
                }
                System.out.println(i + " resolved");
            } catch (NoClassDefFoundError e) {
                System.out.println(i + " " + e.getMessage() + " " + e.getCause());
            } catch (ReflectiveOperationException e) {
                System.out.println(i + " " + e.getClass().getName());
            }
        }
    }
}
