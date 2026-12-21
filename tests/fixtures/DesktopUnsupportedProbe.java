import java.awt.desktop.*;

public class DesktopUnsupportedProbe {
    static Object invoke(int index) {
        switch (index) {
            case 0: return new AboutEvent();
            case 1: return new AppForegroundEvent();
            case 2: return new AppHiddenEvent();
            case 3: return new AppReopenedEvent();
            case 4: return new OpenFilesEvent(null, null);
            case 5: return new OpenURIEvent(null);
            case 6: return new PreferencesEvent();
            case 7: return new PrintFilesEvent(null);
            case 8: return new QuitEvent();
            case 9: return new ScreenSleepEvent();
            case 10: return new SystemSleepEvent();
            case 11: return new UserSessionEvent(UserSessionEvent.Reason.LOCK);
            case 12: return QuitStrategy.values();
            case 13: return QuitStrategy.valueOf("NORMAL_EXIT");
            case 14: return UserSessionEvent.Reason.values();
            case 15: return UserSessionEvent.Reason.valueOf("REMOTE");
            case 16: return QuitStrategy.values().length;
            case 17: return UserSessionEvent.Reason.values()[0];
            default: throw new AssertionError();
        }
    }
    static int count;
    public static void main(String[] args) {
        for (int i = 0; i < 18; ++i) {
            try {
                invoke(i);
                throw new AssertionError(i);
            } catch (UnsupportedOperationException expected) {
                if (expected.getClass() != UnsupportedOperationException.class)
                    throw new AssertionError(expected);
            }
        }
        AboutHandler callback = event -> count++;
        callback.handleAbout(null);
        if (count != 1) throw new AssertionError();
        if (!java.util.EventObject.class.isAssignableFrom(OpenFilesEvent.class)
                || !SystemEventListener.class.isAssignableFrom(AppHiddenListener.class)
                || !java.util.EventListener.class.isAssignableFrom(UserSessionListener.class))
            throw new AssertionError();
        System.out.println("unsupported");
    }
}
