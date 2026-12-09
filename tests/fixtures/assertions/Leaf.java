package test.assertions.deep;

public final class Leaf {
    public static boolean exercise() {
        boolean enabled = false;
        assert enabled = true;
        return enabled;
    }

    public static Class<?> neighbor() {
        return Neighbor.class;
    }

    public static boolean exerciseNeighbor() {
        return Neighbor.exercise();
    }
}

final class Neighbor {
    static boolean exercise() {
        boolean enabled = false;
        assert enabled = true;
        return enabled;
    }
}
