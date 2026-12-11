public class DefinedHierarchyParent {
    public static final class Sibling extends DefinedHierarchyParent {
        @Override
        public String greet() {
            return "sibling";
        }

        @Override
        public StringBuilder extend(StringBuilder output, int value) {
            return output.append(greet()).append(value);
        }

        @Override
        public void fail(RuntimeException failure) {
            throw failure;
        }
    }

    private static int count = 10;
    private static int initializations;
    private static Object retained;
    private final String inherited;

    static {
        initializations++;
    }

    public DefinedHierarchyParent() {
        count++;
        inherited = "parent field";
    }

    public static int count() {
        return count;
    }

    public static int initializations() {
        return initializations;
    }

    public static void retain(Object value) {
        retained = value;
    }

    public static Object retained() {
        return retained;
    }

    public String inherited() {
        return inherited;
    }

    public String greet() {
        return "parent";
    }

    public String callVirtual() {
        return greet();
    }

    public StringBuilder extend(StringBuilder output, int value) {
        return output.append("parent").append(value);
    }

    public void fail(RuntimeException failure) {
        throw new UnsupportedOperationException("parent body");
    }

    public Class<?> parentType() {
        return DefinedHierarchyParent.class;
    }
}
