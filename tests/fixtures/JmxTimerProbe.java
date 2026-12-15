import java.util.Arrays;
import java.util.Date;
import java.util.concurrent.CountDownLatch;
import java.util.concurrent.TimeUnit;
import javax.management.InstanceNotFoundException;
import javax.management.MBeanNotificationInfo;
import javax.management.Notification;
import javax.management.NotificationListener;
import javax.management.timer.Timer;
import javax.management.timer.TimerMBean;
import javax.management.timer.TimerNotification;

public class JmxTimerProbe {
    static void table(Timer timer) throws Exception {
        TimerMBean api = timer;
        System.out.println(api.isEmpty() + "/" + api.isActive() + "/" + api.getSendPastNotifications());
        Date future = new Date(4102444800000L);
        Integer a = api.addNotification("z", "first", "value", future);
        Integer b = api.addNotification("a", "second", null, future, 42);
        Integer c = api.addNotification("z", null, null, future, 31, 2);
        Integer d = api.addNotification("repeat", "periodic", timer, future, 100, 3, true);
        future.setTime(1);
        api.getDate(a).setTime(2);
        System.out.println(api.getDate(a).getTime() + "/" + api.getPeriod(a) + "/" + api.getNbOccurences(a));
        System.out.println(api.getNotificationType(a) + "/" + api.getNotificationMessage(a) + "/" + api.getNotificationUserData(a));
        System.out.println(api.getPeriod(b) + "/" + api.getFixedRate(c) + "/" + api.getNbOccurences(c));
        System.out.println(api.getFixedRate(d) + "/" + (api.getNotificationUserData(d) == timer));
        System.out.println(api.getAllNotificationIDs() + "/" + api.getNotificationIDs("z"));
        MBeanNotificationInfo info = timer.getNotificationInfo()[0];
        System.out.println(info.getName() + "/" + info.getDescription() + "/" + Arrays.toString(info.getNotifTypes()));
        api.removeNotifications("z");
        api.removeNotification(d);
        System.out.println(api.getNbNotifications() + "/" + api.getDate(c) + "/" + api.getPeriod(d));
        try { api.removeNotification(a); throw new AssertionError(); }
        catch (InstanceNotFoundException e) { System.out.println(e.getMessage()); }
        try { api.removeNotifications("z"); throw new AssertionError(); }
        catch (InstanceNotFoundException e) { System.out.println(e.getMessage()); }
        api.removeAllNotifications();
        for (int i = 0; i < 3; i++) {
            try {
                api.addNotification("x", null, null, i == 0 ? null : future, i == 1 ? -1 : 0, i == 2 ? -1 : 0);
                throw new AssertionError();
            } catch (IllegalArgumentException e) { System.out.println(e.getMessage()); }
        }
        Date past = new Date(0);
        System.out.println(api.addNotification("old", null, null, past) + "/" + (past.getTime() > 0));
        Thread.sleep(20);
        api.start();
        api.start();
        System.out.println(api.isActive() + "/" + api.isEmpty());
        timer.preDeregister();
        System.out.println(api.isActive());
    }

    static void delivery(final Timer timer, boolean fixedRate) throws Exception {
        final CountDownLatch latch = new CountDownLatch(3);
        final Date date = new Date(System.currentTimeMillis() + 120);
        final Integer id = timer.addNotification("tick", "message", "extra", date, 30, 3, fixedRate);
        NotificationListener listener = new NotificationListener() {
            int count;
            public void handleNotification(Notification n, Object handback) {
                TimerNotification t = (TimerNotification)n;
                System.out.println(t.getType() + "/" + t.getMessage() + "/" + t.getUserData() + "/"
                        + (t.getSource() == timer) + "/" + t.getNotificationID().equals(id) + "/"
                        + (t.getTimeStamp() == date.getTime() + count++ * 30L) + "/" + t.getSequenceNumber());
                latch.countDown();
            }
        };
        timer.addNotificationListener(listener, null, null);
        timer.setSendPastNotifications(true);
        timer.start();
        if (!latch.await(5, TimeUnit.SECONDS)) throw new AssertionError("timeout");
        timer.stop();
        timer.removeNotificationListener(listener);
    }

    static void restart() throws Exception {
        final Timer timer = new Timer();
        final CountDownLatch done = new CountDownLatch(1);
        timer.addNotificationListener(new NotificationListener() {
            public void handleNotification(Notification n, Object handback) {
                System.out.println(n.getType() + "/" + timer.isActive() + "/" + n.getSequenceNumber());
                if ("live".equals(n.getType())) {
                    timer.removeAllNotifications();
                    done.countDown();
                }
            }
        }, null, null);
        try {
            timer.setSendPastNotifications(true);
            timer.addNotification("past", null, null, new Date(0), 5, 2);
            Thread.sleep(40);
            timer.start();
            System.out.println(timer.isEmpty());
            timer.stop();
            timer.start();
            timer.addNotification("live", null, null, new Date(), 20);
            if (!done.await(5, TimeUnit.SECONDS)) throw new AssertionError("live timeout");
            System.out.println(timer.isEmpty());
        } finally { timer.stop(); }
    }

    public static void main(String[] args) throws Exception {
        Timer timer = new Timer();
        try {
            TimerNotification n = new TimerNotification("type", timer, 123, 456, "text", 789);
            System.out.println(n.getNotificationID() + "/" + n.getSequenceNumber() + "/" + n.getTimeStamp());
            table(timer);
            delivery(timer, false);
            delivery(timer, true);
        } finally { timer.stop(); }
        restart();
    }
}
