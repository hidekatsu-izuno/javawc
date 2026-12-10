import java.awt.Color;
import java.awt.Graphics2D;
import java.awt.image.BufferedImage;

public final class HeadlessStrokeProbe {
    private static final String[] OPERATIONS = {
        "line", "reverse", "rectangle", "vertical", "horizontal", "point", "negative",
    };

    public static void main(String[] args) {
        for (int format = BufferedImage.TYPE_INT_RGB; format <= BufferedImage.TYPE_BYTE_INDEXED; format++) {
            BufferedImage image = new BufferedImage(11, 11, format);
            Graphics2D graphics = image.createGraphics();
            graphics.setBackground(new Color(0, true));
            for (int alpha : new int[] {128, 255}) {
                graphics.setColor(new Color((alpha << 24) | 0x009a5342, true));
                for (int operation = 0; operation < OPERATIONS.length; operation++) {
                    int hash = draw(image, graphics, operation);
                    System.out.println(format + ":" + alpha + ":" + OPERATIONS[operation] + ":" + hash);
                }
            }
            graphics.dispose();
        }
    }

    private static int draw(BufferedImage image, Graphics2D graphics, int operation) {
        int hash = 1;
        for (int x = -2; x <= 12; x += 2) {
            for (int y = -2; y <= 12; y += 2) {
                graphics.setClip(null);
                graphics.clearRect(0, 0, 11, 11);
                graphics.setClip(1, 1, 9, 8);
                switch (operation) {
                    case 0:
                        graphics.drawLine(x, y, 10 - x, 11 - y);
                        break;
                    case 1:
                        graphics.drawLine(10 - x, 11 - y, x, y);
                        break;
                    case 2:
                        graphics.drawRect(x, y, 4, 4);
                        break;
                    case 3:
                        graphics.drawRect(x, y, 0, 4);
                        break;
                    case 4:
                        graphics.drawRect(x, y, 4, 0);
                        break;
                    case 5:
                        graphics.drawRect(x, y, 0, 0);
                        break;
                    case 6:
                        graphics.drawRect(x, y, -1, -1);
                        break;
                    default:
                        throw new AssertionError(operation);
                }
                for (int row = 0; row < 11; row++) {
                    for (int column = 0; column < 11; column++) {
                        hash = 31 * hash + image.getRGB(column, row);
                    }
                }
            }
        }
        return hash;
    }
}
