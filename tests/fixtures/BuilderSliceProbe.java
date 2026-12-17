public final class BuilderSliceProbe {
    private static void slice(String text, boolean buffer, int start, int end, int op) {
        StringBuilder a = new StringBuilder(text);
        StringBuffer b = new StringBuffer(text);
        a.setLength(4);
        b.setLength(4);
        try {
            CharSequence s;
            if (op == 0) s = buffer ? b.substring(start) : a.substring(start);
            else if (op == 1) s = buffer ? b.substring(start, end) : a.substring(start, end);
            else s = buffer ? b.subSequence(start, end) : a.subSequence(start, end);
            a.setCharAt(0, 'z');
            b.setCharAt(0, 'z');
            System.out.print((s instanceof String) + ":" + (s == "") + ":" + s.length());
            for (int i = 0; i < s.length(); i++) System.out.print(":" + (int) s.charAt(i));
            System.out.println();
        } catch (IndexOutOfBoundsException e) {
            System.out.println(e.getClass().getName() + ":" + e.getMessage());
        }
    }

    public static void main(String[] args) {
        int[] indices = {-1, 0, 2, 4, 5, Integer.MIN_VALUE, Integer.MAX_VALUE};
        for (String text : new String[]{"a😀bc", "abcdé"}) {
            for (boolean buffer : new boolean[]{false, true}) {
                for (int start : indices) {
                    slice(text, buffer, start, 0, 0);
                    for (int end : indices) {
                        slice(text, buffer, start, end, 1);
                        slice(text, buffer, start, end, 2);
                    }
                }
            }
        }
    }
}
