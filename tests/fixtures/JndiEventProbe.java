import javax.naming.*;
import javax.naming.event.*;

public class JndiEventProbe implements NamespaceChangeListener, ObjectChangeListener {
    static class Directory extends InitialContext implements EventContext {
        NamingListener listener;
        Directory() throws NamingException { super(true); }
        public void addNamingListener(Name target, int scope, NamingListener listener) {
            addNamingListener(target.toString(), scope, listener);
        }
        public void addNamingListener(String target, int scope, NamingListener listener) {
            this.listener = listener;
        }
        public void removeNamingListener(NamingListener listener) {
            if (this.listener == listener) this.listener = null;
        }
        public boolean targetMustExist() { return false; }
    }

    static class Change extends NamingEvent {
        Change(EventContext ctx, int kind, Binding after, Binding before) {
            super(ctx, kind, after, before, "revision");
        }
        boolean valid() {
            return type == getType() && changeInfo == getChangeInfo()
                && newBinding == getNewBinding() && oldBinding == getOldBinding();
        }
    }

    String trace = "";
    public void objectAdded(NamingEvent e) { trace += "+" + e.getType(); }
    public void objectRemoved(NamingEvent e) { trace += "-" + e.getType(); }
    public void objectRenamed(NamingEvent e) { trace += ">" + e.getType(); }
    public void objectChanged(NamingEvent e) { trace += "*" + e.getType(); }
    public void namingExceptionThrown(NamingExceptionEvent e) { trace += "/" + e.getException().getMessage(); }

    public static void main(String[] args) throws Exception {
        Directory dir = new Directory();
        EventContext context = dir;
        JndiEventProbe listener = new JndiEventProbe();
        context.addNamingListener("base", EventContext.SUBTREE_SCOPE, listener);
        Binding after = new Binding("new", "value");
        Binding before = new Binding("old", "value");
        for (int kind = 0; kind <= 4; kind++) {
            Change change = new Change(context, kind, after, before);
            if (change.getSource() != dir || change.getEventContext() != dir ||
                    change.getOldBinding() != before || change.getNewBinding() != after ||
                    !change.valid()) throw new AssertionError();
            change.dispatch(dir.listener);
        }
        NamingException error = new NamingException("failure");
        NamingExceptionEvent failure = new NamingExceptionEvent(dir, error);
        failure.dispatch(dir.listener);
        System.out.println(listener.trace);
        System.out.println(failure.getEventContext() == dir && failure.getException() == error);
        context.removeNamingListener(listener);
        System.out.println(dir.listener == null && !context.targetMustExist());
        System.out.println(EventContext.class.isAssignableFrom(EventDirContext.class));
        try { new Change(null, 0, null, null); }
        catch (IllegalArgumentException expected) { System.out.println("null source"); }
        Change added = new Change(context, NamingEvent.OBJECT_ADDED, null, null);
        try { added.dispatch(null); }
        catch (NullPointerException expected) { System.out.println("null listener"); }
        try { added.dispatch(new NamingListener() {
            public void namingExceptionThrown(NamingExceptionEvent e) {}
        }); }
        catch (ClassCastException expected) { System.out.println("wrong listener"); }
        new Change(context, -1, null, null).dispatch(null);
    }
}
