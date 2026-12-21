public class RunFrameLocals {
    public static void main(String[] args) {
        var instance = new FrameLocals();
        int[] values = {1, 2};
        String[] strings = {"A"};
        Integer[] integers = {5};
        Double decimal = 3.5;
        var left = new FrameLeft();
        var right = new FrameRight();
        if (FrameLocals.custom(left, right, 0) != left || FrameLocals.custom(left, right, 1) != right)
            throw new AssertionError();
        if (FrameLocals.same("A", "B", 0) != "A" || FrameLocals.same("A", "B", 1) != "B"
                || FrameLocals.number(integers[0], decimal, 0) != integers[0]
                || FrameLocals.number(integers[0], decimal, 1) != decimal
                || FrameLocals.arrays(strings, integers, 0) != integers
                || FrameLocals.arrays(strings, integers, 1) != strings
                || FrameLocals.nullable("A", 0) != "A" || FrameLocals.nullable("A", 1) != null)
            throw new AssertionError();
        if (instance.self() != instance || FrameLocals.empty() != null || FrameLocals.array(values) != values
                || FrameLocals.copy(5L, "test", 0) != "test" || FrameLocals.copy(5L, "test", 1) != null)
            throw new AssertionError();
        if (instance.instance(null, 0) != 3 || instance.instance(null, 1) != 1
                || FrameLocals.mixed(0) != 2 || FrameLocals.mixed(1) != 3
                || FrameLocals.full("", 1L, 2d, 3f, 0) != 3 || FrameLocals.full("", 1L, 2d, 3f, 1) != 4
                || FrameLocals.sparse(0) != 5 || FrameLocals.sparse(2) != 2
                || FrameLocals.overlap(0) != 4 || FrameLocals.overlap(2) != 2
                || FrameLocals.conflict(0) != 5 || FrameLocals.conflict(1) != 5
                || FrameLocals.chop(0) != 0 || FrameLocals.chop(1) != 1 || FrameLocals.chop(-1) != 2
                || FrameLocals.join(0) != 0 || FrameLocals.join(9) != 9 || FrameLocals.stack(0) != 1)
            throw new AssertionError();
    }
}
