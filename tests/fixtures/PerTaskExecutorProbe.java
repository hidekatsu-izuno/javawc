import java.util.concurrent.*;

public class PerTaskExecutorProbe {
    static void check(ExecutorService service) throws Exception {
        try (service) {
            Callable<Thread> task = Thread::currentThread;
            Thread first = service.submit(task).get();
            Thread second = service.submit(task).get();
            System.out.println(first.isVirtual() + ":" + second.isVirtual() + ":" + (first != second));
        }
        System.out.println(service.isTerminated());
        try {
            service.execute(() -> {});
            throw new AssertionError();
        } catch (RejectedExecutionException expected) {
            System.out.println("rejected");
        }
    }

    public static void main(String[] args) throws Exception {
        check(Executors.newThreadPerTaskExecutor(Executors.defaultThreadFactory()));
        check(Executors.newVirtualThreadPerTaskExecutor());
        try {
            Executors.newThreadPerTaskExecutor(null);
            throw new AssertionError();
        } catch (NullPointerException expected) {
            System.out.println("null");
        }
    }
}
