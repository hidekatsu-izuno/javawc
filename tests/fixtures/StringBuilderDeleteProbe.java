public final class StringBuilderDeleteProbe {
    private static void show(Runnable action) {
        try { action.run(); }
        catch (StringIndexOutOfBoundsException e) {
            System.out.println(e.getClass().getSimpleName() + ":" + e.getMessage());
        }
    }

    public static void main(String[] args) {
        StringBuilder builder = new StringBuilder("alpha-βeta");
        int capacity = builder.capacity();
        String snapshot = builder.toString();
        System.out.println("middle:" + (builder.delete(2, 6) == builder) + ":" + builder);
        System.out.println("clamp:" + (builder.delete(3, Integer.MAX_VALUE) == builder) + ":" + builder);
        System.out.println("empty:" + (builder.delete(3, Integer.MAX_VALUE) == builder) + ":" + builder);
        System.out.println("capacity:" + (builder.capacity() == capacity) + ":" + snapshot);
        show(() -> builder.delete(-1, 1));
        show(() -> builder.delete(-5, Integer.MAX_VALUE));
        show(() -> builder.delete(2, 1));
        show(() -> builder.delete(4, Integer.MAX_VALUE));
        show(() -> builder.delete(0, -2));
        show(() -> builder.deleteCharAt(-1));
        show(() -> builder.deleteCharAt(3));
        System.out.println("unchanged:" + builder);
        System.out.println("clear:" + (builder.delete(0, builder.length()) == builder) + ":" + builder.length() +
            ":" + builder.append("ascii") + ":" + builder.capacity());
        StringBuilder pair = new StringBuilder("x😀y");
        pair.delete(1, 2);
        System.out.println("utf16:" + (int) pair.charAt(1) + ":" + pair.length() + ":" + pair.deleteCharAt(1));
        StringBuffer buffer = new StringBuffer("prefix-data");
        String copy = buffer.toString();
        System.out.println("buffer:" + (buffer.delete(0, 7) == buffer) + ":" + copy + ":" +
            buffer.deleteCharAt(1) + ":" + buffer.delete(1, 1));
        show(() -> buffer.delete(7, 2));
    }
}
