public class StringCodePointsProbe {
    public static void main(String[] args) {
        int[] points = {0x110000, 'A', 0x1f600, 0xd800, 0xffff, 0x10ffff, -1};
        print(points, 1, 5);
        print(points, 1, 2);
        print(points, 2, 1);
        print(points, 3, 2);
        print(points, 7, 0);
        print(points, 8, 0);
        print(points, 0, 0);
        print(points, 0, 1);
        print(points, 6, 1);
        print(points, -1, 1);
        print(points, -1, -2);
        print(points, 1, -2);
        print(points, 1, Integer.MAX_VALUE);
        print(points, Integer.MAX_VALUE, Integer.MAX_VALUE);
        print(null, 0, 0);
        print(null, -1, 1);
        print(null, 1, -2);
        print(new int[] {0x1f600, -1, 0x110000}, 0, 3);
        print(new int[] {0x1f600, 0x110000, -1}, 0, 3);
        String frozen = new String(points, 1, 2);
        points[1] = '!';
        units("immutable", frozen);

        String text = "A\ud83d\ude00\ud800B\udc00\ud83d\ude01";
        for (int[] indices : new int[][] {
                {0, text.length()}, {1, 3}, {1, 2}, {2, 3}, {3, 6}, {4, 4},
                {-1, 2}, {3, 1}, {0, -1}, {0, Integer.MAX_VALUE},
                {text.length(), text.length()}, {text.length() + 1, text.length() + 1}
        }) {
            String name = "count/" + indices[0] + "/" + indices[1];
            try {
                System.out.println(name + "=" + text.codePointCount(indices[0], indices[1]));
            } catch (RuntimeException exception) {
                System.out.println(name + " -> " + exception.getClass().getSimpleName() + ":"
                        + exception.getMessage());
            }
        }
        System.out.println("latin=" + "plain\u00ff".codePointCount(0, 6));
    }

    private static void print(int[] points, int offset, int count) {
        String name = (points == null ? "null/" : "") + offset + "/" + count;
        try {
            units(name, new String(points, offset, count));
        } catch (RuntimeException exception) {
            System.out.println(name + " -> " + exception.getClass().getSimpleName() + ":" + exception.getMessage());
        }
    }

    private static void units(String name, String value) {
        System.out.print(name + "=" + value.length());
        for (int i = 0; i < value.length(); i++) {
            System.out.print(" " + Integer.toHexString(value.charAt(i)));
        }
        System.out.println();
    }
}
