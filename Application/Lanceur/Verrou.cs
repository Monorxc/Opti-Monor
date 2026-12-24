// Les verrous que se partagent Opti Monor.exe et Batteries.exe. Sans droits précis, celui d'un programme ouvert en administrateur serait interdit à
// un programme normal : recliquer sur Opti Monor faisait alors planter le deuxième, au lieu de ramener la fenêtre devant. Compilé dans les deux.
using System;
using System.Security.AccessControl;
using System.Security.Principal;
using System.Threading;

static class Verrou
{
    static readonly IdentityReference[] Moi = { WindowsIdentity.GetCurrent().User, new SecurityIdentifier(WellKnownSidType.InteractiveSid, null) };

    static MutexSecurity Droits()
    {
        var droits = new MutexSecurity();
        foreach (var qui in Moi) droits.AddAccessRule(new MutexAccessRule(qui, MutexRights.FullControl, AccessControlType.Allow));
        return droits;
    }

    // premier : personne d'autre ne l'a. Interdit : il existe, donc quelqu'un l'a.
    public static Mutex Prendre(string nom, out bool premier)
    {
        try { return new Mutex(true, nom, out premier, Droits()); }
        catch (UnauthorizedAccessException) { premier = false; return null; }
    }

    // Chacun son tour. Interdit (une ancienne version ouverte en administrateur) : on s'en passe.
    public static Mutex Partager(string nom)
    {
        bool neuf;
        try { return new Mutex(false, nom, out neuf, Droits()); }
        catch (UnauthorizedAccessException) { return new Mutex(false); }
    }

    public static EventWaitHandle Signal(string nom)
    {
        bool neuf; var droits = new EventWaitHandleSecurity();
        foreach (var qui in Moi) droits.AddAccessRule(new EventWaitHandleAccessRule(qui, EventWaitHandleRights.FullControl, AccessControlType.Allow));
        return new EventWaitHandle(false, EventResetMode.AutoReset, nom, out neuf, droits);
    }
}
