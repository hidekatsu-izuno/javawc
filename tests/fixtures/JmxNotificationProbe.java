import java.util.ArrayList;
import java.util.List;
import javax.management.ListenerNotFoundException;
import javax.management.MBeanNotificationInfo;
import javax.management.Notification;
import javax.management.NotificationBroadcasterSupport;
import javax.management.NotificationEmitter;
import javax.management.NotificationFilter;
import javax.management.NotificationListener;

public final class JmxNotificationProbe {
    private static final class CustomNotification extends Notification {
        CustomNotification() {
            super("source-type", "initial", 1);
        }

        void checkSourceField() {
            source = "shadow";
            System.out.println("shadow|" + source + "|" + getSource());
            setSource("set");
            System.out.println("set|" + source + "|" + getSource());
        }
    }

    private static final class Broadcaster extends NotificationBroadcasterSupport {
        private final StringBuilder events;

        Broadcaster(List<Runnable> pending, StringBuilder events, MBeanNotificationInfo... info) {
            super(pending::add, info);
            this.events = events;
        }

        @Override
        protected void handleNotification(NotificationListener listener, Notification notice, Object handback) {
            events.append("override:");
            super.handleNotification(listener, notice, handback);
        }
    }

    private interface Checked {
        void run() throws Exception;
    }

    private static void failure(String label, Checked action) {
        try {
            action.run();
            throw new AssertionError("Expected failure in " + label);
        } catch (Exception error) {
            System.out.println(label + "|" + error.getClass().getSimpleName() + "|" + error.getMessage());
        }
    }

    public static void main(String[] args) throws Exception {
        Notification notice = new Notification("change", "source", 3, 54, "message");
        System.out.println("value|" + notice.getType() + "|" + notice.getSource() + "|"
                + notice.getSequenceNumber() + "|" + notice.getTimeStamp() + "|" + notice.getMessage());
        System.out.println("text|" + notice);
        notice.setSequenceNumber(4);
        notice.setTimeStamp(55);
        notice.setSource(null);
        Object user = new Object();
        notice.setUserData(user);
        System.out.println("updated|" + notice.getSequenceNumber() + "|" + notice.getTimeStamp()
                + "|" + notice.getSource() + "|" + (user == notice.getUserData()));
        System.out.println("defaults|" + new Notification(null, "one", 2).getMessage().isEmpty()
                + "|" + (new Notification("type", "one", 2, "detail").getTimeStamp() > 0)
                + "|" + new Notification("type", "one", 2, 101).getTimeStamp());
        failure("source-null", () -> new Notification("type", null, 1));
        new CustomNotification().checkSourceField();
        System.out.println("declared|" + Notification.class.getDeclaredField("source")
                .getDeclaringClass().getName());

        String[] types = {"change", "other"};
        MBeanNotificationInfo declaration = new MBeanNotificationInfo(types, "Notice", "description");
        types[0] = "external change";
        declaration.getNotifTypes()[0] = "returned change";
        MBeanNotificationInfo clone = (MBeanNotificationInfo) declaration.clone();
        System.out.println("notification-info|" + clone.getName() + "|" + clone.getDescription()
                + "|" + clone.getNotifTypes()[0] + "|" + (clone != declaration));
        MBeanNotificationInfo empty = new MBeanNotificationInfo(null, "empty", "empty");
        System.out.println("empty-types|" + empty.getNotifTypes().length + "|"
                + (empty.getNotifTypes() == empty.getNotifTypes()));

        NotificationBroadcasterSupport direct = new NotificationBroadcasterSupport();
        System.out.println("empty-info|" + direct.getNotificationInfo().length + "|"
                + (direct.getNotificationInfo() == new NotificationBroadcasterSupport().getNotificationInfo()));
        failure("listener-null", () -> direct.addNotificationListener(null, null, null));
        StringBuilder received = new StringBuilder();
        NotificationListener listener = (n, handback) -> received.append(n.getSequenceNumber()).append(handback);
        NotificationFilter filter = n -> n.getType().equals("change");
        Object first = new String("a");
        Object second = new String("b");
        NotificationEmitter asInterface = direct;
        asInterface.addNotificationListener(listener, filter, first);
        asInterface.addNotificationListener(listener, filter, first);
        asInterface.addNotificationListener(listener, null, second);
        failure("different-handback", () -> asInterface.removeNotificationListener(listener, filter, new String("a")));
        asInterface.removeNotificationListener(listener, filter, first);
        direct.sendNotification(null);
        direct.sendNotification(notice);
        System.out.println("remove-exact|" + received);
        asInterface.removeNotificationListener(listener);
        direct.sendNotification(notice);
        System.out.println("remove-all|" + received);
        failure("missing-listener", () -> asInterface.removeNotificationListener(listener));

        NotificationListener tail = (n, h) -> received.append("tail;");
        NotificationListener late = (n, h) -> received.append("late;");
        NotificationListener mutator = new NotificationListener() {
            private boolean firstNotice = true;
            @Override
            public void handleNotification(Notification n, Object handback) {
                received.append("mutate;");
                if (firstNotice) {
                    firstNotice = false;
                    try {
                        direct.removeNotificationListener(tail);
                    } catch (ListenerNotFoundException error) {
                        throw new AssertionError(error);
                    }
                    direct.addNotificationListener(late, null, null);
                }
            }
        };
        received.setLength(0);
        direct.addNotificationListener(mutator, null, null);
        direct.addNotificationListener((n, h) -> { throw new IllegalStateException("listener"); }, null, null);
        direct.addNotificationListener((n, h) -> received.append("wrong;"), n -> {
            throw new IllegalStateException("filter");
        }, null);
        direct.addNotificationListener(tail, null, null);
        direct.sendNotification(notice);
        direct.sendNotification(notice);
        System.out.println("snapshot|" + received);

        List<Runnable> pending = new ArrayList<>();
        StringBuilder deferred = new StringBuilder();
        MBeanNotificationInfo[] description = { declaration };
        Broadcaster async = new Broadcaster(pending, deferred, description);
        description[0] = null;
        async.getNotificationInfo()[0] = null;
        async.addNotificationListener((n, h) -> deferred.append(h).append(n.getType()), filter, "queued:");
        async.sendNotification(new Notification("ignore", "source", 2));
        async.sendNotification(notice);
        System.out.println("deferred|" + pending.size() + "|" + deferred.length()
                + "|" + (async.getNotificationInfo()[0] == declaration));
        pending.get(0).run();
        System.out.println("delivered|" + deferred);

        NotificationBroadcasterSupport fatal = new NotificationBroadcasterSupport();
        fatal.addNotificationListener((n, h) -> {}, n -> { throw new AssertionError("filter error"); }, null);
        try {
            fatal.sendNotification(notice);
        } catch (AssertionError expected) {
            System.out.println("filter-error|" + expected.getMessage());
        }
    }
}
