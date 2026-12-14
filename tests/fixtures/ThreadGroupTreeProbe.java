@SuppressWarnings({"removal", "deprecation"})
public final class ThreadGroupTreeProbe {
    static final class Restricted extends ThreadGroup {
        Restricted(ThreadGroup parent, String name) { super(parent, name); }
    }

    static void show(ThreadGroup root, int capacity, boolean recursive) {
        ThreadGroup[] groups = new ThreadGroup[capacity];
        int count = root.enumerate(groups, recursive);
        System.out.println("groups " + count);
        for (int i = 0; i < count; i++) System.out.println(groups[i].getName());
    }

    public static void main(String[] args) throws InterruptedException {
        ThreadGroup root = new ThreadGroup("probe");
        ThreadGroup left = new ThreadGroup(root, "left");
        ThreadGroup right = new ThreadGroup(root, "right");
        ThreadGroup leaf = new ThreadGroup(left, "leaf");
        root.checkAccess();
        root.setMaxPriority(6);
        System.out.println(root.activeGroupCount() + " " + left.activeGroupCount());
        show(root, 4, false);
        show(root, 2, true);
        show(root, 0, true);
        ThreadGroup[] buffer = {root, root, root, root};
        System.out.println(root.enumerate(buffer));
        for (ThreadGroup group : buffer) System.out.println(group.getName());
        try { root.enumerate((ThreadGroup[])null); }
        catch (NullPointerException ex) { System.out.println("null array"); }
        try { root.enumerate(new Restricted[1]); }
        catch (ArrayStoreException ex) { System.out.println("component type"); }

        Thread worker = new Thread(leaf, () -> {
            System.out.println(root.activeCount() + " " + right.activeCount());
            right.interrupt();
            System.out.println(Thread.interrupted());
            root.interrupt();
            System.out.println(Thread.interrupted());
            System.out.println(Thread.interrupted());
        }, "member");
        worker.start();
        worker.join();
        System.out.println(root.activeCount());
        root.list();
        root.destroy();
        System.out.println(root.isDestroyed() + " " + leaf.isDestroyed());
        System.out.println(root.activeGroupCount());
        // Keep weakly held child groups alive throughout the walk.
        System.out.println(left.getName() + right.getName() + leaf.getName());
    }
}
