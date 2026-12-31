import sys, os; sys.path.insert(0,os.path.dirname(os.path.abspath(__file__)))
from communs2 import *
import threading
quoi=sys.argv[2]; threading.Timer(int(sys.argv[3]),lambda:(dire('TROP LONG'),os._exit(9))).start()
import importlib; importlib.import_module(quoi).tout(); dire('fini'); os._exit(0)
