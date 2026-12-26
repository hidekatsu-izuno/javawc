import java.util.ArrayList;
import java.util.List;

public class ArenaEdgeProbe {
    // Eligible closed-class arena candidate (final, extends Object, final primitive + self-ref fields).
    private static final class TreeNode {
        final TreeNode left;
        final TreeNode right;
        final int value;
        final long tag;

        TreeNode(TreeNode left, TreeNode right, int value, long tag) {
            this.left = left;
            this.right = right;
            this.value = value;
            this.tag = tag;
        }
    }

    // Escaping node (stored in List<Object>): MUST stay on WasmGC heap, NOT arena!
    private static final class EscapingNode {
        final EscapingNode next;
        final int value;

        EscapingNode(EscapingNode next, int value) {
            this.next = next;
            this.value = value;
        }
    }

    private static TreeNode build(int depth, int seed) {
        if (depth == 0) {
            return new TreeNode(null, null, seed, seed * 1000003L);
        }
        return new TreeNode(
            build(depth - 1, seed * 2 + 1),
            build(depth - 1, seed * 2 + 2),
            seed,
            seed * 1000003L);
    }

    private static long check(TreeNode n) {
        if (n.left == null) {
            return n.value ^ n.tag;
        }
        return (n.value ^ n.tag) + check(n.left) - check(n.right);
    }

    private static long testLoopAndLongLived() {
        TreeNode longLived = build(10, 1);
        long sum = 0;
        // 500 iterations of depth-10 trees would exceed initial 64KiB page many times
        // without loop watermark reset, verifying reuse & growth.
        for (int i = 0; i < 200; i++) {
            TreeNode temp = build(9, i);
            sum += check(temp);
            if (i == 50) {
                // Verify reference identity (== / !=) on arena nodes
                TreeNode a = new TreeNode(null, null, 7, 70L);
                TreeNode b = new TreeNode(null, null, 7, 70L);
                TreeNode a2 = a;
                if (a == b || a != a2 || a == null || null != a.left) {
                    throw new AssertionError("ref eq failed");
                }
            }
        }
        sum += check(longLived);
        return sum;
    }

    private static String testNullDeref() {
        TreeNode leaf = new TreeNode(null, null, 1, 2L);
        try {
            return "val=" + leaf.left.value;
        } catch (NullPointerException e) {
            return "NPE:" + (e.getMessage() != null && e.getMessage().contains("left"));
        }
    }

    private static String testExceptionUnwind() {
        long before = 0;
        for (int i = 0; i < 40; i++) {
            try {
                before += throwingRoot(i);
            } catch (RuntimeException e) {
                before += 1;
            }
        }
        return "unwind=" + before;
    }

    private static long throwingRoot(int i) {
        TreeNode t = build(10, i);
        long v = check(t);
        if ((i & 1) == 0) {
            throw new RuntimeException("boom");
        }
        return v;
    }

    private static String testEscaping() {
        List<Object> list = new ArrayList<>();
        EscapingNode head = null;
        for (int i = 0; i < 10; i++) {
            head = new EscapingNode(head, i);
            list.add(head);
        }
        int sum = 0;
        for (Object o : list) {
            EscapingNode n = (EscapingNode) o;
            sum += n.value;
        }
        return "esc=" + sum + ",cls=" + list.get(0).getClass().getSimpleName();
    }

    public static void main(String[] args) {
        System.out.println("loop=" + testLoopAndLongLived());
        System.out.println("npe=" + testNullDeref());
        System.out.println(testExceptionUnwind());
        System.out.println(testEscaping());
    }
}
