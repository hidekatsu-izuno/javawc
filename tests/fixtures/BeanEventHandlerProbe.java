import java.beans.EventHandler;
import java.lang.reflect.Proxy;

public class BeanEventHandlerProbe {
    public interface Listener {
        void changed(Event event);
        void ignored(Event event);
    }

    public static class Event {
        public Event getNested() { return this; }
        public String text() { return "hello"; }
        public boolean isReady() { return true; }
    }

    public static class Target {
        private final Child child = new Child();
        public Child getChild() { return child; }
        public void ping() { System.out.println("ping"); }
        public void receive(Event event) { System.out.println(event.text()); }
        public void receive(Object value) { throw new AssertionError("wrong overload"); }
        public void fail() { throw new IllegalStateException("failed"); }
    }

    public static class Child {
        public void setTitle(String value) { System.out.println("title=" + value); }
        public void setReady(boolean value) { System.out.println("ready=" + value); }
    }

    public static void main(String[] args) {
        Target target = new Target();
        Event event = new Event();
        Listener ping = EventHandler.create(Listener.class, target, "ping");
        ping.ignored(event);
        System.out.println(ping.equals(ping));
        System.out.println(ping.equals(event));
        System.out.println(ping.hashCode() == System.identityHashCode(ping));
        System.out.println(ping.toString().equals(ping.getClass().getName() + "@"
                + Integer.toHexString(ping.hashCode())));
        EventHandler.create(Listener.class, target, "receive", "").changed(event);
        Listener title = EventHandler.create(Listener.class, target, "child.title", "nested.text", "changed");
        EventHandler handler = (EventHandler) Proxy.getInvocationHandler(title);
        System.out.println(handler.getListenerMethodName() + "/" + handler.getEventPropertyName());
        title.ignored(null);
        System.out.println(handler.getTarget() == target);
        title.changed(event);
        System.out.println(handler.getTarget() == target.getChild());
        System.out.println(handler.getAction());
        title.changed(event);
        EventHandler.create(Listener.class, target.getChild(), "ready", "ready").changed(event);
        try { EventHandler.create(Listener.class, target, "fail").changed(event); }
        catch (IllegalStateException e) { System.out.println(e.getMessage()); }
        try { EventHandler.create(Listener.class, target, "missing").changed(event); }
        catch (RuntimeException e) { System.out.println(e.getClass().getName()); }
        try { EventHandler.create(Listener.class, target, "receive", "unknown").changed(event); }
        catch (RuntimeException e) { System.out.println(e.getClass().getName()); }
        try { new EventHandler(null, "ping", null, null); }
        catch (NullPointerException e) { System.out.println(e.getMessage()); }
        try { EventHandler.create(Listener.class, target, null); }
        catch (NullPointerException e) { System.out.println(e.getMessage()); }
        try { EventHandler.create(null, target, "ping"); }
        catch (NullPointerException e) { System.out.println(e.getMessage()); }
    }
}
