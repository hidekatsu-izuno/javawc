public class DormantThreadProbe {
    public static void main(String[] args) throws InterruptedException {
        Dormant dormant = new Dormant();
        Thread.sleep(1);
        System.out.println("never started " + !dormant.isAlive());
    }

    private static class Dormant extends Thread {
        @Override
        @SuppressWarnings("deprecation")
        public void run() {
            stop();
        }
    }
}
