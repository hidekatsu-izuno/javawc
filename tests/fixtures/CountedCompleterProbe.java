import java.util.concurrent.CountedCompleter;
import java.util.concurrent.ForkJoinPool;
import java.util.concurrent.ForkJoinTask;
import java.util.concurrent.TimeUnit;
import java.util.concurrent.TimeoutException;

public class CountedCompleterProbe {
    static class Node extends CountedCompleter<Integer> {
        private final String name;
        private Integer value;
        boolean propagate = true;

        Node(String name) { this.name = name; }
        Node(String name, Node parent) { super(parent); this.name = name; }
        Node(String name, Node parent, int count) { super(parent, count); this.name = name; }

        public void compute() { tryComplete(); }
        protected void setRawResult(Integer n) { value = n; }
        public Integer getRawResult() { return value; }

        public void onCompletion(CountedCompleter<?> source) {
            System.out.println(name + " from " + ((Node) source).name);
        }
        public boolean onExceptionalCompletion(Throwable failure, CountedCompleter<?> source) {
            System.out.println(name + " " + failure.getClass().getName() + "/" + ((Node) source).name);
            return propagate;
        }
    }

    static final class Deferred extends ForkJoinTask<String> {
        String result;
        boolean immediate;

        protected boolean exec() {
            result = "initial";
            return immediate;
        }

        public String getRawResult() { return result; }
        protected void setRawResult(String value) { result = value; }
    }

    static void pending() {
        Node root = new Node("root");
        Node child = new Node("child", root, 2);
        System.out.println(child.getCompleter() == root && child.getRoot() == root);
        System.out.println(child.compareAndSetPendingCount(0, 10));
        System.out.println(child.compareAndSetPendingCount(2, 1));
        child.addToPendingCount(2);
        System.out.println(child.getPendingCount() + "/" + child.decrementPendingCountUnlessZero());
        child.setPendingCount(1);
        System.out.println(child.firstComplete() == null);
        System.out.println(child.decrementPendingCountUnlessZero());
        System.out.println(child.firstComplete() == child && child.nextComplete() == root);
        System.out.println(root.nextComplete() == null && root.isDone() && !child.isDone());
    }

    static void complete() {
        Node root = new Node("root");
        Node middle = new Node("middle", root, 1);
        Node a = new Node("a", middle);
        Node b = new Node("b", middle);
        a.tryComplete();
        System.out.println(middle.getPendingCount() + "/" + root.isDone());
        b.tryComplete();
        System.out.println(root.isDone() + "/" + middle.isDone() + "/" + b.isDone());
        root.reinitialize();
        b.propagateCompletion();
        System.out.println(root.isDone() + "/" + b.isDone());
        root.reinitialize();
        b.complete(41);
        System.out.println(root.isDone() + "/" + b.join());
        root.reinitialize();
        a.quietlyCompleteRoot();
        System.out.println(root.isDone() + "/" + a.isDone());
    }

    static void errors() {
        Node root = new Node("root");
        Node child = new Node("child", root);
        child.propagate = false;
        child.completeExceptionally(new IllegalArgumentException());
        System.out.println(child.isCompletedAbnormally() + "/" + root.isDone());
        Node failure = new Node("failure", root) {
            public void compute() { throw new IllegalStateException("failed"); }
        };
        failure.quietlyInvoke();
        System.out.println(failure.isCompletedAbnormally() + "/" + root.isCompletedAbnormally());
    }

    public static void main(String[] args) throws Exception {
        pending();
        complete();
        errors();
        ForkJoinPool pool = new ForkJoinPool(1);
        try {
            Deferred task = new Deferred();
            pool.execute(task);
            // A second submission on the same worker runs after exec() has returned.
            pool.submit(() -> {}).get(5, TimeUnit.SECONDS);
            System.out.println(task.isDone() + "/" + task.getRawResult());
            try {
                task.get(1, TimeUnit.MILLISECONDS);
                throw new AssertionError("completed early");
            } catch (TimeoutException expected) {
                System.out.println("pending");
            }
            task.complete("later");
            System.out.println(task.join());
            task.reinitialize();
            task.immediate = true;
            System.out.println(task.invoke());
            Node tree = new Node("tree") {
                public void compute() {
                    setPendingCount(1);
                    new Node("worker", this).fork();
                    tryComplete();
                }
            };
            pool.submit(tree).get(5, TimeUnit.SECONDS);
            System.out.println(tree.isDone());
        } finally {
            pool.shutdownNow();
            System.out.println(pool.awaitTermination(5, TimeUnit.SECONDS));
        }
    }
}
