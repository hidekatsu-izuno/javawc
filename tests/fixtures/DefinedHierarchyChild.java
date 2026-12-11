interface DefinedHierarchyDefault {
    default String label() {
        return "default";
    }
}

public final class DefinedHierarchyChild extends DefinedHierarchyParent implements DefinedHierarchyDefault {
    private final String name;

    public DefinedHierarchyChild(String name) {
        this.name = name;
    }

    @Override
    public String greet() {
        return "child-" + name;
    }

    public String callParent() {
        return super.greet();
    }

    public String call(DefinedHierarchyParent value) {
        return value.greet();
    }

    public StringBuilder callReference(DefinedHierarchyParent receiver, StringBuilder output, int value) {
        return receiver.extend(output, value);
    }

    public void callFailure(DefinedHierarchyParent receiver, RuntimeException failure) {
        receiver.fail(failure);
    }

    public boolean catchFailure(DefinedHierarchyParent receiver, RuntimeException failure) {
        try {
            receiver.fail(failure);
        } catch (RuntimeException received) {
            return received == failure;
        }
        return false;
    }

    public String callDefault() {
        return label();
    }

    public void retainFromChild(Object value) {
        DefinedHierarchyParent.retain(value);
    }

    public int countFromChild() {
        return DefinedHierarchyParent.count();
    }

    public boolean recognizes(Object value) {
        return value instanceof DefinedHierarchyChild;
    }
}
