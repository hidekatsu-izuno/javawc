import java.util.concurrent.Phaser;
import java.util.concurrent.TimeUnit;
import java.util.concurrent.TimeoutException;

public class PhaserProbe {
    static final class Twice extends Phaser {
        Twice() { super(1); }
        @Override
        protected boolean onAdvance(int phase, int parties) {
            System.out.println("advance " + phase + "/" + parties);
            return phase == 1;
        }
    }

    static void state(Phaser p) {
        System.out.println(p.getPhase() + " " + p.isTerminated() + " " +
                p.getRegisteredParties() + "/" + p.getArrivedParties() + "/" + p.getUnarrivedParties());
        String text = p.toString();
        System.out.println(text.substring(text.indexOf('[')));
    }

    static void invalid(Runnable operation) {
        try {
            operation.run();
            throw new AssertionError("accepted invalid operation");
        } catch (RuntimeException e) {
            System.out.println(e.getClass().getName());
        }
    }

    static void phases() {
        Phaser p = new Phaser();
        System.out.println(p.getParent() == null && p.getRoot() == p);
        state(p);
        invalid(() -> new Phaser(-1));
        invalid(() -> new Phaser(65536));
        invalid(() -> p.bulkRegister(-1));
        invalid(() -> p.arrive());
        invalid(() -> new Phaser(65535).register());
        System.out.println(p.register() + "/" + p.bulkRegister(2));
        System.out.println(p.arrive() + "/" + p.arriveAndDeregister());
        state(p);
        System.out.println(p.arriveAndAwaitAdvance());
        state(p);
        System.out.println(p.arriveAndDeregister() + "/" + p.arriveAndDeregister());
        state(p);
        System.out.println(p.arrive() + "/" + p.register() + "/" + p.bulkRegister(0));
        Phaser twice = new Twice();
        System.out.println(twice.arriveAndAwaitAdvance());
        System.out.println(twice.arriveAndAwaitAdvance());
        state(twice);
    }

    static void tree() {
        Phaser root = new Phaser(1);
        Phaser child = new Phaser(root);
        Phaser leaf = new Phaser(child, 2);
        System.out.println(child.getParent() == root && leaf.getRoot() == root);
        state(root);
        state(child);
        state(leaf);
        System.out.println(leaf.arrive() + "/" + leaf.arrive());
        state(root);
        System.out.println(root.arrive());
        state(leaf);
        System.out.println(leaf.arriveAndDeregister() + "/" + leaf.arriveAndDeregister());
        state(child);
        state(root);
        System.out.println(leaf.register());
        state(root);
        System.out.println(root.arrive() + "/" + leaf.arriveAndAwaitAdvance());
        state(leaf);
        child.forceTermination();
        state(root);
        state(leaf);
    }

    static void waiting() throws Exception {
        Phaser p = new Phaser(1);
        System.out.println(p.awaitAdvance(-8) + "/" + p.awaitAdvanceInterruptibly(2));
        for (long millis : new long[]{-1, 0, 1}) {
            try {
                p.awaitAdvanceInterruptibly(0, millis, TimeUnit.MILLISECONDS);
                throw new AssertionError();
            } catch (TimeoutException expected) {
                System.out.println("timeout " + p.getPhase());
            }
        }
        Thread.currentThread().interrupt();
        try {
            p.awaitAdvanceInterruptibly(0);
        } catch (InterruptedException expected) {
            System.out.println("interrupt " + Thread.interrupted());
        }
        Thread t = new Thread(() -> {
            Thread.currentThread().interrupt();
            System.out.println("advance " + p.awaitAdvance(0) + "/" + Thread.interrupted());
        });
        t.start();
        p.arrive();
        t.join();
        Phaser two = new Phaser(2);
        Thread worker = new Thread(() -> {
            for (int i = 0; i < 5; i++) two.arriveAndAwaitAdvance();
        });
        worker.start();
        for (int i = 0; i < 5; i++) {
            int previous = two.arrive();
            System.out.println(two.awaitAdvanceInterruptibly(previous, 5, TimeUnit.SECONDS));
        }
        worker.join();
        state(two);
    }

    public static void main(String[] args) throws Exception {
        phases();
        tree();
        waiting();
    }
}
