package demo;
import java.awt.*;
import java.awt.event.*;

public class BrowserMain implements ActionListener {
    private final TextField input = new TextField("Hello", 12);
    private final Checkbox upper = new Checkbox("Uppercase");
    private final Label output = new Label("Waiting");
    public static void main(String[] args) {
        if (GraphicsEnvironment.isHeadless()) {
            System.out.println("headless " + (args.length == 0 ? "" : args[0]));
            try { new Frame(); }
            catch (HeadlessException expected) { System.out.println("no screen"); }
            return;
        }
        new BrowserMain().open();
    }
    void open() {
        Frame frame = new Frame("Greetings");
        frame.setLayout(new FlowLayout());
        input.getAccessibleContext().setAccessibleName("Greeting");
        frame.add(input);
        frame.add(upper);
        Button b = new Button("Apply");
        b.addActionListener(this);
        frame.add(b);
        frame.add(output);
        frame.setSize(500, 140);
        frame.setVisible(true);
    }
    public void actionPerformed(ActionEvent event) {
        String s = input.getText();
        output.setText(upper.getState() ? s.toUpperCase() : s);
    }
}
