public class StringOffsetProbe {
    @SuppressWarnings("deprecation")
    public static void main(String[] args) {
        byte[] bytes = {0, 1, 127, -1, -128};
        System.out.println(new String(bytes, -1).hashCode());
        System.out.println(new String(bytes, 0x1234, 1, 3).hashCode());
        System.out.println(new String(bytes, 0, bytes.length, 0).length());
        "a\u1234\ud83d\ude00".getBytes(1, 4, bytes, 1);
        for (byte value : bytes) {
            System.out.println((int) value);
        }
        char[] chars = {'a', 'b', 'c'};
        new String(chars, 1, 2).getChars(0, 2, chars, 0);
        System.out.println(new String(chars));
        try {
            new String(bytes, 0, -1, 1);
        } catch (IndexOutOfBoundsException e) {
            System.out.println(e.getClass().getName());
        }
        StringBuilder builder = new StringBuilder("abc");
        StringBuffer buffer = new StringBuffer("def");
        String a = new String(builder);
        String b = new String(buffer);
        builder.setCharAt(1, 'x');
        buffer.setLength(0);
        System.out.println(a + b);
        try {
            new String((StringBuilder) null);
        } catch (NullPointerException expected) {
            System.out.println("null");
        }
        String text = "a\ud83d\ude00\ud800b\udc00";
        for (int i = -1; i <= text.length() + 1; i++) {
            for (int offset : new int[]{Integer.MIN_VALUE, -4, -2, -1, 0, 1, 2, 4, Integer.MAX_VALUE}) {
                try {
                    System.out.println(text.offsetByCodePoints(i, offset));
                } catch (IndexOutOfBoundsException e) {
                    System.out.println(e.getClass().getName());
                }
            }
        }
    }
}
