import java.util.concurrent.ForkJoinTask;

public class ForkInterruptibleRunProbe {
    public static void main(String[] args) {
        int[] count = {0};
        Runnable run = () -> count[0]++;
        ForkJoinTask<?> first = ForkJoinTask.adaptInterruptible(run);
        ForkJoinTask<String> second = ForkJoinTask.adaptInterruptible(run, "ok");
        System.out.println(first.invoke() + "/" + second.invoke() + "/" + count[0]);
        System.out.println(second.cancel(true));
        try {
            ForkJoinTask.adaptInterruptible((Runnable) null);
        } catch (NullPointerException expected) {
            System.out.println("null runnable");
        }
    }
}
