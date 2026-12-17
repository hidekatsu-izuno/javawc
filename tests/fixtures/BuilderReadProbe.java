public final class BuilderReadProbe {
    static void read(boolean buffer, int op, int i, int j, int dstStart) {
        StringBuilder a = new StringBuilder(32).append("x😀y\ud800\udc00");
        StringBuffer b = new StringBuffer(32).append(a);
        a.setLength(5);
        b.setLength(5);
        char[] dst = op == 5 ? null : new char[]{'a','b','c','d'};
        try {
            switch (op) {
                case 0: System.out.println(buffer ? b.codePointAt(i) : a.codePointAt(i)); return;
                case 1: System.out.println(buffer ? b.codePointBefore(i) : a.codePointBefore(i)); return;
                case 2: System.out.println(buffer ? b.codePointCount(i, j) : a.codePointCount(i, j)); return;
                case 3: System.out.println(buffer ? b.offsetByCodePoints(i, j) : a.offsetByCodePoints(i, j)); return;
                default:
                    if (buffer) b.getChars(i, j, dst, dstStart);
                    else a.getChars(i, j, dst, dstStart);
            }
        } catch (RuntimeException e) {
            System.out.println(e.getClass().getName() + ":" + e.getMessage());
        }
        if (op == 4) System.out.println((int)dst[0] + "," + (int)dst[1] + "," + (int)dst[2] + "," + (int)dst[3]);
    }
    public static void main(String[] args) {
        for (boolean buffer : new boolean[]{false, true}) {
            for (int i : new int[]{-1, 0, 1, 2, 3, 4, 5, 6, Integer.MIN_VALUE, Integer.MAX_VALUE}) {
                read(buffer, 0, i, 0, 0);
                read(buffer, 1, i, 0, 0);
                for (int j : new int[]{-2, 0, 2, 5, 6}) {
                    read(buffer, 2, i, j, 0);
                    read(buffer, 3, i, j, 0);
                }
            }
            for (int[] r : new int[][]{{-1,2},{2,1},{0,6},{0,5},{1,3},{2,5},{5,5}}) {
                read(buffer, 5, r[0], r[1], 0);
                for (int dst : new int[]{-1,0,1,4,Integer.MAX_VALUE}) read(buffer, 4, r[0], r[1], dst);
            }
        }
    }
}
