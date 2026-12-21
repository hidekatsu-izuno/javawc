package demo;

import java.awt.*;
import java.awt.event.*;

public class BrowserCounter {
    public static void main(String[] args) {
        Frame frame = new Frame("Counter");
        frame.setLayout(new FlowLayout());
        frame.setBounds(47, 31, 340, 160);
        frame.add(new Controls());
        frame.setVisible(true);
    }

    static class PaintedPanel extends Panel {
        int count;
        public void paint(Graphics g) {
            super.paint(g);
            g.setColor(count == 0 ? Color.RED : Color.BLUE);
            g.fillRect(0, 0, 4, 4);
        }
    }

    static class Controls extends PaintedPanel implements ActionListener {
        final Button button = new Button("Increment");
        final Label output = new Label("Waiting");
        Controls() {
            add(button);
            add(output);
            button.setActionCommand("count");
            button.addActionListener(this);
        }
        public void actionPerformed(ActionEvent e) {
            if (e.getSource() != button || e.getID() != ActionEvent.ACTION_PERFORMED ||
                    !"count".equals(e.getActionCommand())) throw new AssertionError();
            output.setText("Count " + ++count);
            repaint(0, 0, 4, 4);
        }
    }
}
