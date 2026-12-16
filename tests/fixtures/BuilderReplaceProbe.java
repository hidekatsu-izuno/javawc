public class BuilderReplaceProbe {
    public static void main(String[] args) {
        StringBuilder b = new StringBuilder(4);
        b.append("abcd");
        String snapshot = b.toString();
        System.out.println((b.replace(1, 3, "hello") == b) + ":" + b + ":" + b.capacity() + ":" + snapshot);
        System.out.println(b.replace(2, 5, "β"));
        System.out.println(b.replace(1, 1, "😀"));
        System.out.println(b.replace(3, Integer.MAX_VALUE, ""));
        System.out.println(b.replace(1, 2, "").length() + ":" + (int) b.charAt(1));
        System.out.println(b.replace(0, b.length(), "end").insert(1, "Z").insert(0, '!'));
        for (int start : new int[] {-1, 6, 3, 1}) {
            try {
                b.replace(start, 2, null);
            } catch (StringIndexOutOfBoundsException e) {
                System.out.println("bounds " + e.getMessage());
            } catch (NullPointerException e) {
                System.out.println("null");
            }
        }
        System.out.println("unchanged " + b);
        StringBuffer buffer = new StringBuffer("abcd");
        String before = buffer.toString();
        System.out.println((buffer.replace(0, 2, "xyz") == buffer) + ":" + buffer + ":" + before);
        System.out.println(buffer.replace(2, 20, "β").replace(0, 0, "start"));
    }
}
