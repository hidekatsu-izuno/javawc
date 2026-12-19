package demo;

import java.awt.*;
import java.awt.event.*;

public class BrowserComponentEvents extends ComponentAdapter {
    private final TextField field = new TextField("Sample", 10);
    private final Label log = new Label("Waiting");
    private String events = "";
    private int step;

    public static void main(String[] args) {
        new BrowserComponentEvents().open();
    }

    void open() {
        Frame frame = new Frame("Component events");
        frame.setLayout(new FlowLayout(FlowLayout.LEFT, 8, 8));
        field.getAccessibleContext().setAccessibleName("Sample");
        frame.add(field);
        Button change = new Button("Change");
        change.addActionListener(e -> change());
        frame.add(change);
        frame.add(log);
        field.addComponentListener(this);
        ComponentListener[] listeners = field.getComponentListeners();
        if (listeners.length != 1 || listeners[0] != this) throw new AssertionError();
        listeners[0] = null;
        if (field.getComponentListeners()[0] != this) throw new AssertionError();
        frame.setSize(660, 220);
        frame.setVisible(true);
    }

    private void change() {
        step++;
        if (step == 1) {
            field.setBounds(24, 70, 180, 36);
            field.setBounds(24, 70, 180, 36);
        } else if (step == 2) {
            field.setVisible(false);
            field.setVisible(false);
        } else if (step == 3) {
            field.setVisible(true);
        } else {
            field.removeComponentListener(this);
            if (field.getComponentListeners().length != 0) throw new AssertionError();
            field.setSize(210, 36);
            log.setText(events + " stopped");
        }
    }

    private void record(ComponentEvent e, int id, String name) {
        if (e.getComponent() != field || e.getID() != id || !EventQueue.isDispatchThread())
            throw new AssertionError();
        events = events.length() == 0 ? name : events + " " + name;
        log.setText(events);
    }

    public void componentResized(ComponentEvent e) { record(e, ComponentEvent.COMPONENT_RESIZED, "size"); }
    public void componentMoved(ComponentEvent e) { record(e, ComponentEvent.COMPONENT_MOVED, "move"); }
    public void componentShown(ComponentEvent e) { record(e, ComponentEvent.COMPONENT_SHOWN, "show"); }
    public void componentHidden(ComponentEvent e) { record(e, ComponentEvent.COMPONENT_HIDDEN, "hide"); }
}
