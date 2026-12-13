public class VirtualInitializationWaitProbe {
    public static void main(String[] args) throws InterruptedException {
        ClassInitializationThreadsProbe.run(Thread.ofVirtual().factory());
    }
}
