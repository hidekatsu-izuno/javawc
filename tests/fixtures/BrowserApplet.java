package demo;
import java.applet.Applet;
import java.awt.*;

public class BrowserApplet extends Applet {
    private int clicks;
    private Label result;
    public void init() {
        System.out.println("init");
        setSize(340, 170);
        Button b = new Button("Count");
        b.addActionListener(e -> {
            clicks++;
            result.setText(e.getActionCommand() + " " + clicks);
            repaint();
        });
        add(b);
        result = new Label("Waiting");
        add(result);
        addMouseListener(new java.awt.event.MouseAdapter() {
            public void mouseClicked(java.awt.event.MouseEvent e) {
                result.setText("Click " + e.getX() + "," + e.getY() + " button " + e.getButton());
            }
        });
        addKeyListener(new java.awt.event.KeyAdapter() {
            public void keyTyped(java.awt.event.KeyEvent e) {
                result.setText("Typed " + e.getKeyChar());
            }
        });
        addFocusListener(new java.awt.event.FocusAdapter() {
            public void focusGained(java.awt.event.FocusEvent e) {
                result.setText("Focus " + hasFocus());
            }
        });
    }
    public void start() { showStatus("Started"); System.out.println("start"); }
    public void paint(Graphics g) {
        g.setColor(clicks == 0 ? Color.RED : Color.BLUE);
        g.fillRect(20, 65, 35, 35);
    }
    public void stop() { System.out.println("stop"); }
    public void destroy() { System.out.println("destroy"); }
}
