public class PackageHierarchyProbe {
    interface Indirect extends shared.Marker {}
    static class Impl implements Indirect {
        static { System.out.println("init Impl"); }
    }
    static class Child extends shared.Parent {
        static { System.out.println("init Child"); }
    }
    static class Direct extends shared.Parent {
        static { System.out.println("init Direct"); }
    }
    static class DirectImpl implements Indirect {
        static { System.out.println("init DirectImpl"); }
    }
    private static Object use(int mode, Object value) {
        switch (mode) {
            case 0: return (shared.Marker) value;
            case 1: return value instanceof shared.Marker;
            case 2: return new shared.Marker[1].length;
            case 3: return new shared.Marker[1][2].length;
            case 4: return new shared.Parent[-1].length;
            case 5: return value instanceof Indirect;
            case 6: return new Impl[1].length;
            default: return new Child[1][1].length;
        }
    }
    private static void operands() {
        System.out.println("null " + use(0, null) + " " + use(1, null));
        for (int mode = 0; mode < 8; mode++) {
            for (int attempt = 0; attempt < 2; attempt++) {
                try {
                    Object result = use(mode, new Object());
                    System.out.println(mode + " " + result);
                } catch (SecurityException | ClassCastException | NegativeArraySizeException failure) {
                    System.out.println(mode + " " + failure.getClass().getName());
                } catch (NoClassDefFoundError missing) {
                    System.out.println(mode + " missing " + missing.getMessage() + " "
                            + (missing.getCause() instanceof ClassNotFoundException));
                }
            }
        }
    }
    public static void main(String[] args) throws Exception {
        boolean sealed = args[0].equals("sealed");
        if (sealed) Class.forName("shared.Gate");
        operands();
        if (args[0].equals("missing")) return;
        if (!sealed) {
            try {
                Class.forName("shared.Gate");
                throw new AssertionError("Operand did not define the package");
            } catch (SecurityException expected) {
                System.out.println("late sealing rejected");
            }
        }
        for (int n = 0; n < 2; n++) {
            try {
                new Direct();
                System.out.println("constructed");
            } catch (SecurityException e) {
                System.out.println("direct rejected");
            }
            try {
                new DirectImpl();
                System.out.println("implemented");
            } catch (SecurityException e) {
                System.out.println("interface rejected");
            }
        }
        for (String name : new String[]{"Impl", "Child", "Indirect"}) {
            for (boolean initialize : new boolean[]{false, true, true}) {
                try {
                    Class<?> type = Class.forName("PackageHierarchyProbe$" + name, initialize,
                            PackageHierarchyProbe.class.getClassLoader());
                    System.out.println("loaded " + type.getName());
                } catch (SecurityException e) {
                    System.out.println(name + " rejected");
                }
            }
        }
        if (!sealed) Class.forName("shared.Marker");
    }
}
