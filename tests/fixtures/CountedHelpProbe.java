import java.util.concurrent.CountedCompleter;
import java.util.concurrent.ForkJoinPool;
import java.util.concurrent.ForkJoinTask;
import java.util.concurrent.RejectedExecutionException;
import java.util.concurrent.TimeUnit;

public class CountedHelpProbe {
    static final StringBuilder log = new StringBuilder();

    static final class Node extends CountedCompleter<Void> {
        final String name;
        Node(Node parent, String name, int pending) {
            super(parent, pending);
            this.name = name;
        }
        public void compute() {
            log.append(name);
            tryComplete();
        }
    }

    static void state(Node root) {
        System.out.println(log + "/" + root.getPendingCount() + "/" + root.isDone()
                + "/" + ForkJoinTask.getQueuedTaskCount());
    }

    static void help() {
        Node root = new Node(null, "root", 2);
        Node first = new Node(root, "A", 0);
        Node middle = new Node(root, "middle", 0);
        Node second = new Node(middle, "B", 0);
        Node third = new Node(root, "C", 0);
        first.fork();
        second.fork();
        third.fork();
        root.helpComplete(0);
        root.helpComplete(-1);
        state(root);
        root.helpComplete(1);
        state(root);
        middle.helpComplete(1);
        state(root);
        root.helpComplete(3);
        state(root);
        System.out.println(first.isDone() + "/" + second.isDone() + "/" + third.isDone());

        Node next = new Node(null, "next", 0);
        Node bottom = new Node(next, "D", 0);
        ForkJoinTask<?> unrelated = ForkJoinTask.adapt(() -> { log.append("X"); });
        bottom.fork();
        unrelated.fork();
        next.helpComplete(2);
        state(next);
        System.out.println(bottom.tryUnfork() + "/" + unrelated.tryUnfork() + "/" + unrelated.tryUnfork());
        next.helpComplete(1);
        state(next);

        Node stopped = new Node(null, "stopped", 0);
        Node left = new Node(stopped, "Y", 0);
        Node right = new Node(stopped, "E", 0);
        left.fork();
        right.fork();
        stopped.helpComplete(2);
        stopped.helpComplete(1);
        state(stopped);
        System.out.println(left.tryUnfork() + "/" + ForkJoinTask.getQueuedTaskCount());
    }

    public static void main(String[] args) throws Exception {
        ForkJoinPool pool = new ForkJoinPool(1);
        try {
            pool.submit(CountedHelpProbe::help).get(5, TimeUnit.SECONDS);
        } finally {
            pool.shutdown();
            System.out.println(pool.awaitTermination(10, TimeUnit.SECONDS));
        }
        System.out.println(log);
        try {
            pool.execute(new Node(null, "rejected", 0));
        } catch (RejectedExecutionException expected) {
            System.out.println("rejected");
        }
    }
}
