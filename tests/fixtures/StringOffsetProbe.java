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
        for (int[] bounds : new int[][] {{-1, -2}, {0, -2}, {4, 0}, {2, Integer.MAX_VALUE}}) {
            try {
                System.out.println(new String(chars, bounds[0], bounds[1]));
            } catch (StringIndexOutOfBoundsException e) {
                System.out.println(e.getMessage());
            }
            try {
                System.out.println(new String(new int[]{65, 66, 67}, bounds[0], bounds[1]));
            } catch (StringIndexOutOfBoundsException e) {
                System.out.println(e.getMessage());
            }
            try {
                System.out.println(String.copyValueOf(chars, bounds[0], bounds[1]));
            } catch (StringIndexOutOfBoundsException e) {
                System.out.println(e.getMessage());
            }
            try {
                System.out.println(new String(bytes, 0, bounds[0], bounds[1]));
            } catch (StringIndexOutOfBoundsException e) {
                System.out.println(e.getMessage());
            }
        }
        try {
            System.out.println(new String((char[]) null, -1, -2));
        } catch (RuntimeException e) {
            System.out.println(e.getClass().getName());
        }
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
        for (String s : new String[]{"", "ab\u00ff", "ab\u0100", text}) {
            for (int index : new int[]{Integer.MIN_VALUE, -1, 0, 1, 2, 3, 4, 5, s.length(), Integer.MAX_VALUE}) {
                try {
                    System.out.println((int) s.charAt(index));
                } catch (IndexOutOfBoundsException e) {
                    System.out.println("charAt " + e);
                }
                try {
                    System.out.println(s.codePointAt(index));
                } catch (IndexOutOfBoundsException e) {
                    System.out.println("codePointAt " + e);
                }
            }
        }
        String empty = new String("");
        for (int offset : new int[]{Integer.MIN_VALUE, -1, 0, 1, Integer.MAX_VALUE}) {
            for (String prefix : new String[]{null, "", "a", "bc"}) {
                try {
                    System.out.println("abc".startsWith(prefix, offset));
                } catch (NullPointerException e) {
                    System.out.println("null prefix");
                }
            }
        }
        System.out.println(empty.substring(0) == empty);
        for (String source : new String[] {"abc", text}) {
            System.out.println(source.substring(source.length()) == "");
            System.out.println(source.subSequence(1, 1) == "");
            System.out.println(source.substring(0, source.length()) == source);
            for (int start : new int[] {-1, source.length() + 2}) {
                try {
                    source.substring(start);
                } catch (StringIndexOutOfBoundsException e) {
                    System.out.println(e.getMessage());
                }
            }
            for (int[] bounds : new int[][] {{-1, 2}, {3, 1}, {0, Integer.MAX_VALUE}}) {
                try {
                    source.subSequence(bounds[0], bounds[1]);
                } catch (StringIndexOutOfBoundsException e) {
                    System.out.println(e.getMessage());
                }
            }
        }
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
