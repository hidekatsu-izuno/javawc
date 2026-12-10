import java.lang.ref.PhantomReference;
import java.lang.ref.Reference;
import java.lang.ref.ReferenceQueue;
import java.lang.reflect.Method;

public final class PhantomReferenceProbe {
    private static Object kept;
    private static volatile Revived revived;

    private static final class Revived {
        @Override
        protected void finalize() {
            revived = this;
        }
    }

    private static PhantomReference<Revived> registerFinalizable(ReferenceQueue<Revived> queue) {
        return new PhantomReference<>(new Revived(), queue);
    }

    private static boolean enqueued(ReferenceQueue<?> queue, Reference<?> reference) throws Exception {
        for (int attempt = 0; attempt < 100; attempt++) {
            System.gc();
            if (queue.poll() == reference) return true;
            Thread.sleep(1);
        }
        return false;
    }

    public static void main(String[] args) throws Exception {
        ReferenceQueue<Object> queue = new ReferenceQueue<>();
        kept = new Object();
        PhantomReference<Object> live = new PhantomReference<>(kept, queue);
        PhantomReference<Object> manual = new PhantomReference<>(kept, queue);
        PhantomReference<Object> cleared = new PhantomReference<>(kept, queue);
        PhantomReference<Object> none = new PhantomReference<>(kept, null);
        PhantomReference<Object> empty = new PhantomReference<>(null, queue);
        System.gc();
        System.out.println("held=" + (live.get() == null) + "/" + (queue.poll() == null));
        try {
            Method refersTo = Reference.class.getMethod("refersTo", Object.class);
            System.out.println("refersTo=" + refersTo.invoke(live, kept) + "/" + refersTo.invoke(live, new Object())
                + "/" + refersTo.invoke(empty, new Object[] { null }));
        } catch (NoSuchMethodException expected) {
            System.out.println("refersTo=absent");
        }
        cleared.clear();
        System.out.println("manual=" + manual.enqueue() + "/" + (queue.poll() == manual)
            + "/" + manual.enqueue() + "/" + none.enqueue() + "/" + (empty.get() == null));
        kept = null;
        System.out.println("collected=" + enqueued(queue, live) + "/" + (queue.poll() == null));
        ReferenceQueue<Revived> finalized = new ReferenceQueue<>();
        PhantomReference<Revived> after = registerFinalizable(finalized);
        for (int attempt = 0; attempt < 100 && revived == null; attempt++) {
            System.gc();
            System.runFinalization();
            Thread.sleep(1);
        }
        System.out.println("revived=" + (revived != null) + "/" + (finalized.poll() == null));
        revived = null;
        System.out.println("finalized=" + enqueued(finalized, after) + "/" + (after.get() == null));
        System.out.println("type=" + PhantomReference.class.getGenericSuperclass());
    }
}
