import java.util.Arrays;

public class DeepArrayTextProbe {
    public static void main(String[] args) {
        Object[] root = new Object[3];
        Object[] child = {root, null, "x", new String[]{"s", null}, new Object[0]};
        root[0] = child;
        root[1] = root;
        root[2] = child;
        System.out.println(Arrays.deepToString(root));
        System.out.println(Arrays.deepToString(null));
        System.out.println(Arrays.deepToString(new Object[]{new int[]{-1}, new byte[]{-2},
            new boolean[]{true, false}, new char[]{'a'}, new short[]{-4}, new long[]{5},
            new float[]{1.5f}, new double[]{2.25}, new int[][]{{1}, {2}}}));
    }
}
