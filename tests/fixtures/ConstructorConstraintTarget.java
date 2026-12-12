public final class ConstructorConstraintTarget {
    static {
        System.out.println("initialize");
    }

    public ConstructorConstraintTarget(ConstructorConstraintValue value) {
        throw new AssertionError("constructor ran");
    }
}

final class ConstructorConstraintValue {}
