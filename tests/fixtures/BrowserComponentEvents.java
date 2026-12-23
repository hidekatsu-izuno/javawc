package demo;

import java.awt.*;
import java.awt.event.*;

public class BrowserComponentEvents extends ComponentAdapter {
    private final TextField field = new TextField("Sample", 10);
    private final Label log = new Label("Waiting");
    private String events = "";
    private int step;
    private int actions;
    private int presses;
    private boolean showSize;

    public static void main(String[] args) {
        new BrowserComponentEvents().open();
    }

    void open() {
        Frame frame = new Frame("Component events");
        frame.setLayout(new FlowLayout(FlowLayout.LEFT, 8, 8));
        field.getAccessibleContext().setAccessibleName("Sample");
        frame.add(field);
        Button change = new Button("Change");
        Toolkit toolkit = frame.getToolkit();
        if (toolkit.isDynamicLayoutActive()
                || !Boolean.TRUE.equals(toolkit.getDesktopProperty("awt.dynamicLayoutSupported"))
                || !Integer.valueOf(3).equals(toolkit.getDesktopProperty("awt.mouse.numButtons"))
                || !Integer.valueOf(50).equals(toolkit.getDesktopProperty("DnD.Autoscroll.interval")))
            throw new AssertionError("desktop properties");
        java.beans.PropertyChangeListener property = e -> { throw new AssertionError(); };
        toolkit.addPropertyChangeListener("sample", property);
        if (toolkit.getPropertyChangeListeners("sample")[0] != property) throw new AssertionError();
        toolkit.removePropertyChangeListener("sample", property);
        if (toolkit.getPropertyChangeListeners("sample").length != 0) throw new AssertionError();
        AWTEventListener observer = e -> {
            if (e.getSource() != change) return;
            if (e.getID() == ActionEvent.ACTION_PERFORMED) actions++;
            if (e.getID() == MouseEvent.MOUSE_PRESSED && ((MouseEvent)e).getButton() == 2)
                presses++;
            if (e.getID() == MouseEvent.MOUSE_RELEASED && ((MouseEvent)e).getButton() == 2)
                log.setText("Observed middle " + presses);
        };
        toolkit.addAWTEventListener(observer, AWTEvent.ACTION_EVENT_MASK | AWTEvent.MOUSE_EVENT_MASK);
        change.addActionListener(e -> {
            if (step >= 4) return;
            if (actions != step + 1) throw new AssertionError("toolkit action order");
            change();
            if (step == 4) {
                toolkit.removeAWTEventListener(observer);
                if (toolkit.getAWTEventListeners().length != 0) throw new AssertionError();
            }
        });
        frame.add(change);
        frame.add(log);
        Button live = new Button("Live resize");
        live.addActionListener(e -> {
            boolean active = !toolkit.isDynamicLayoutActive();
            toolkit.setDynamicLayout(active);
            showSize = true;
            if (toolkit.isDynamicLayoutActive() != active) throw new AssertionError("resize mode");
            log.setText(active ? "Live" : "On release");
        });
        frame.add(live);
        frame.addComponentListener(new ComponentAdapter() {
            public void componentResized(ComponentEvent e) {
                if (showSize) log.setText("Size " + frame.getWidth() + "x" + frame.getHeight());
            }
        });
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
