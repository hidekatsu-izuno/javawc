public class ThreadTextProbe {
    static void show(Thread thread) {
        String text = thread.toString();
        String prefix = "Thread[#" + thread.getId() + ",";
        if (text.startsWith(prefix)) text = "Thread[#id," + text.substring(prefix.length());
        System.out.println(text);
        System.out.println(thread.getState());
    }

    public static void main(String[] args) throws Exception {
        show(Thread.currentThread());
        Thread worker = new Thread(new ThreadGroup("workers"), () -> {
            Thread.currentThread().setName("renamed");
            show(Thread.currentThread());
        }, "東京");
        worker.setPriority(4);
        show(worker);
        worker.start();
        worker.join();
        show(worker);
        show(new Thread(""));
    }
}
