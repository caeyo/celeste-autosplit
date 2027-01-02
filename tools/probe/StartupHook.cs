using System;
using System.Reflection;
using Probe;

internal static class StartupHook
{
    public static void Initialize() =>
        Environment.Exit(Command.Run(() => Host.Run(Assembly.Load("Celeste"))));
}
